#![allow(clippy::unwrap_used)]

use super::*;

fn login(user: &str) -> AutoLogin {
    AutoLogin::new(user, Secret::new("s3nha"))
}

fn line(l: &mut AutoLogin) -> Option<Vec<u8>> {
    l.take_line().map(|z| z.to_vec())
}

#[test]
fn user_then_password_once_each() {
    let mut l = login("admin");
    l.feed(b"Welcome\r\n\r\nlogin: ");
    assert_eq!(l.pending(), Some(Step::Username));
    assert_eq!(line(&mut l).unwrap(), b"admin");
    assert_eq!(l.pending(), None);

    l.feed(b"Password: ");
    assert_eq!(l.pending(), Some(Step::Password));
    assert_eq!(line(&mut l).unwrap(), b"s3nha");
    assert!(!l.is_active());

    // Depois de "login incorreto" nada mais é enviado.
    l.feed(b"\r\nLogin incorrect\r\nlogin: ");
    assert_eq!(l.pending(), None);
    assert_eq!(line(&mut l), None);
}

#[test]
fn password_only_devices_get_the_password() {
    let mut l = login("");
    l.feed(b"\r\nPassword:");
    assert_eq!(l.pending(), Some(Step::Password));
    assert_eq!(line(&mut l).unwrap(), b"s3nha");
}

#[test]
fn password_only_with_a_username_configured_still_works() {
    let mut l = login("admin");
    l.feed(b"Password: ");
    assert_eq!(line(&mut l).unwrap(), b"s3nha");
}

#[test]
fn empty_username_with_a_login_prompt_gives_up() {
    let mut l = login("");
    l.feed(b"login: ");
    assert_eq!(l.pending(), None);
    assert!(!l.is_active());
    l.feed(b"Password: ");
    assert_eq!(l.pending(), None);
}

#[test]
fn all_user_prompt_spellings_are_recognised() {
    for prompt in [
        "login:",
        "Username:",
        "User Name:",
        "USER:",
        "Usuário:",
        "usuario: ",
        "Router login:   ",
    ] {
        let mut l = login("u");
        l.feed(prompt.as_bytes());
        assert_eq!(l.pending(), Some(Step::Username), "{prompt}");
    }
    let mut l = login("u");
    l.feed(b"Usu\xe1rio: ");
    assert_eq!(l.pending(), Some(Step::Username));
    let mut l = login("u");
    l.feed(b"Senha: ");
    assert_eq!(l.pending(), Some(Step::Password));
}

#[test]
fn prompt_in_the_middle_of_text_does_not_match() {
    let mut l = login("admin");
    l.feed(b"Never share your password: it is private.\r\nMOTD line two\r\n");
    assert_eq!(l.pending(), None);
    assert!(l.is_active());
    l.feed(b"login: ");
    assert_eq!(l.pending(), Some(Step::Username));
}

#[test]
fn a_pending_prompt_is_cancelled_when_more_text_follows() {
    let mut l = login("admin");
    l.feed(b"Please type your password:");
    assert_eq!(l.pending(), Some(Step::Password));
    l.feed(b" (just kidding)\r\nlogin incorrect so far");
    assert_eq!(l.pending(), None);
}

#[test]
fn prompt_split_across_chunks_matches() {
    let mut l = login("admin");
    for part in ["Log", "in", ":", " "] {
        l.feed(part.as_bytes());
    }
    assert_eq!(l.pending(), Some(Step::Username));
}

#[test]
fn ansi_around_the_prompt_is_ignored() {
    let mut l = login("admin");
    l.feed(b"\x1b[1;32mlogin:\x1b[0m \x1b[K");
    assert_eq!(l.pending(), Some(Step::Username));
    line(&mut l);
    l.feed(b"\x1b]0;title\x07Pass\x1b[1mword:\x1b(B ");
    assert_eq!(l.pending(), Some(Step::Password));
}

#[test]
fn password_prompt_is_not_taken_before_username_when_text_follows() {
    let mut l = login("admin");
    l.feed(b"password: required\r\n");
    assert_eq!(l.pending(), None);
}

#[test]
fn gives_up_after_16_kib_without_a_prompt() {
    let mut l = login("admin");
    l.feed(&vec![b'x'; MAX_RECEIVED]);
    assert!(l.is_active());
    l.feed(b"y");
    assert!(!l.is_active());
    l.feed(b"login: ");
    assert_eq!(l.pending(), None);
}

#[test]
fn give_up_is_final() {
    let mut l = login("admin");
    l.feed(b"login: ");
    l.give_up();
    assert_eq!(l.pending(), None);
    assert_eq!(line(&mut l), None);
    l.feed(b"login: ");
    assert_eq!(l.pending(), None);
}

#[test]
fn user_prompt_is_not_repeated_while_waiting_for_the_password() {
    let mut l = login("admin");
    l.feed(b"login: ");
    line(&mut l);
    l.feed(b"login: ");
    assert_eq!(l.pending(), None);
    assert!(l.is_active());
}

#[test]
fn debug_never_shows_the_password() {
    let l = login("admin");
    let text = format!("{l:?}");
    assert!(!text.contains("s3nha"));
}

#[test]
fn strip_ansi_handles_truncated_sequences() {
    assert_eq!(strip_ansi(b"ab\x1b[1;3"), b"ab");
    assert_eq!(strip_ansi(b"ab\x1b"), b"ab");
    assert_eq!(strip_ansi(b"\x1b[2Jx\x1b[Hy"), b"xy");
}
