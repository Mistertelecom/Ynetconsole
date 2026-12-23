#![allow(clippy::unwrap_used)]

use super::*;

fn size() -> TerminalSize {
    TerminalSize { cols: 80, rows: 24 }
}

fn parser() -> Parser {
    Parser::new("xterm-256color", size())
}

/// Alimenta de uma vez e devolve (texto, resposta).
fn feed_all(p: &mut Parser, input: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (mut data, mut reply) = (Vec::new(), Vec::new());
    p.feed(input, &mut data, &mut reply);
    (data, reply)
}

/// Alimenta um byte por vez e junta os resultados.
fn feed_bytewise(p: &mut Parser, input: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (mut data, mut reply) = (Vec::new(), Vec::new());
    for b in input {
        p.feed(std::slice::from_ref(b), &mut data, &mut reply);
    }
    (data, reply)
}

#[test]
fn plain_text_passes_through() {
    let (data, reply) = feed_all(&mut parser(), b"hello\r\nworld");
    assert_eq!(data, b"hello\r\nworld");
    assert!(reply.is_empty());
}

#[test]
fn iac_iac_is_a_literal_255() {
    let (data, reply) = feed_all(&mut parser(), &[b'a', IAC, IAC, b'b']);
    assert_eq!(data, [b'a', 255, b'b']);
    assert!(reply.is_empty());
}

#[test]
fn nul_after_cr_is_dropped_but_other_nuls_stay() {
    let (data, _) = feed_all(&mut parser(), b"a\r\0b\0c\r\n");
    assert_eq!(data, b"a\rb\0c\r\n");
}

#[test]
fn nul_after_cr_is_kept_in_binary_mode() {
    let mut p = parser();
    let (_, reply) = feed_all(&mut p, &[IAC, WILL, OPT_BINARY]);
    assert_eq!(reply, [IAC, DO, OPT_BINARY]);
    let (data, _) = feed_all(&mut p, b"a\r\0b");
    assert_eq!(data, b"a\r\0b");
}

#[test]
fn will_echo_and_sga_are_accepted_once() {
    let mut p = parser();
    let (_, reply) = feed_all(
        &mut p,
        &[IAC, WILL, OPT_ECHO, IAC, WILL, OPT_SGA, IAC, DO, OPT_SGA],
    );
    assert_eq!(
        reply,
        [IAC, DO, OPT_ECHO, IAC, DO, OPT_SGA, IAC, WILL, OPT_SGA]
    );
    assert!(p.him_on(OPT_ECHO) && p.him_on(OPT_SGA) && p.us_on(OPT_SGA));
    // Repetir o mesmo pedido não gera resposta: estado igual, nada a dizer.
    let (_, reply) = feed_all(&mut p, &[IAC, WILL, OPT_ECHO, IAC, DO, OPT_SGA]);
    assert!(reply.is_empty());
}

#[test]
fn wont_and_dont_are_answered_only_when_the_state_changes() {
    let mut p = parser();
    // Opção que nunca foi ligada: nada a responder.
    let (_, reply) = feed_all(&mut p, &[IAC, WONT, OPT_ECHO, IAC, DONT, OPT_NAWS]);
    assert!(reply.is_empty());
    feed_all(&mut p, &[IAC, WILL, OPT_ECHO, IAC, DO, OPT_NAWS]);
    let (_, reply) = feed_all(&mut p, &[IAC, WONT, OPT_ECHO, IAC, DONT, OPT_NAWS]);
    assert_eq!(reply, [IAC, DONT, OPT_ECHO, IAC, WONT, OPT_NAWS]);
    assert!(!p.him_on(OPT_ECHO) && !p.us_on(OPT_NAWS));
}

#[test]
fn we_never_agree_to_echo_for_the_server() {
    let (_, reply) = feed_all(&mut parser(), &[IAC, DO, OPT_ECHO]);
    assert_eq!(reply, [IAC, WONT, OPT_ECHO]);
}

#[test]
fn unknown_options_are_refused_without_a_loop() {
    let mut p = parser();
    let (_, reply) = feed_all(&mut p, &[IAC, DO, 99, IAC, WILL, 98, IAC, WILL, OPT_TTYPE]);
    assert_eq!(reply, [IAC, WONT, 99, IAC, DONT, 98, IAC, DONT, OPT_TTYPE]);
    // Equipamento teimoso repetindo os pedidos: a recusa não é repetida.
    let (_, reply) = feed_all(
        &mut p,
        &[
            IAC, DO, 99, IAC, DO, 99, IAC, WILL, 98, IAC, WILL, OPT_TTYPE,
        ],
    );
    assert!(reply.is_empty());
    // E os WONT/DONT que "confirmam" a recusa também não geram resposta.
    let (_, reply) = feed_all(&mut p, &[IAC, DONT, 99, IAC, WONT, 98]);
    assert!(reply.is_empty());
}

#[test]
fn naws_is_sent_when_enabled_and_after_resize() {
    let mut p = parser();
    let (_, reply) = feed_all(&mut p, &[IAC, DO, OPT_NAWS]);
    assert_eq!(
        reply,
        [
            IAC, WILL, OPT_NAWS, IAC, SB, OPT_NAWS, 0, 80, 0, 24, IAC, SE
        ]
    );
    let mut out = Vec::new();
    p.resize(
        TerminalSize {
            cols: 132,
            rows: 43,
        },
        &mut out,
    );
    assert_eq!(out, [IAC, SB, OPT_NAWS, 0, 132, 0, 43, IAC, SE]);
}

#[test]
fn naws_escapes_255_inside_the_size() {
    let mut p = parser();
    feed_all(&mut p, &[IAC, DO, OPT_NAWS]);
    let mut out = Vec::new();
    p.resize(
        TerminalSize {
            cols: 255,
            rows: 511,
        },
        &mut out,
    );
    assert_eq!(out, [IAC, SB, OPT_NAWS, 0, IAC, IAC, 1, IAC, IAC, IAC, SE]);
}

#[test]
fn resize_without_naws_sends_nothing_but_remembers_the_size() {
    let mut p = parser();
    let mut out = Vec::new();
    p.resize(
        TerminalSize {
            cols: 100,
            rows: 30,
        },
        &mut out,
    );
    assert!(out.is_empty());
    let (_, reply) = feed_all(&mut p, &[IAC, DO, OPT_NAWS]);
    assert_eq!(
        reply,
        [
            IAC, WILL, OPT_NAWS, IAC, SB, OPT_NAWS, 0, 100, 0, 30, IAC, SE
        ]
    );
}

#[test]
fn terminal_type_answers_send_with_the_configured_name() {
    let mut p = parser();
    let (_, reply) = feed_all(&mut p, &[IAC, DO, OPT_TTYPE]);
    assert_eq!(reply, [IAC, WILL, OPT_TTYPE]);
    let (_, reply) = feed_all(&mut p, &[IAC, SB, OPT_TTYPE, TTYPE_SEND, IAC, SE]);
    let mut expected = vec![IAC, SB, OPT_TTYPE, TTYPE_IS];
    expected.extend(b"xterm-256color");
    expected.extend([IAC, SE]);
    assert_eq!(reply, expected);
}

#[test]
fn terminal_type_send_is_ignored_when_not_enabled() {
    let (_, reply) = feed_all(&mut parser(), &[IAC, SB, OPT_TTYPE, TTYPE_SEND, IAC, SE]);
    assert!(reply.is_empty());
}

#[test]
fn empty_terminal_type_becomes_unknown() {
    let mut p = Parser::new("", size());
    feed_all(&mut p, &[IAC, DO, OPT_TTYPE]);
    let (_, reply) = feed_all(&mut p, &[IAC, SB, OPT_TTYPE, TTYPE_SEND, IAC, SE]);
    assert_eq!(&reply[4..reply.len() - 2], b"UNKNOWN");
}

#[test]
fn oversized_subnegotiation_is_discarded_and_parsing_recovers() {
    let mut p = parser();
    feed_all(&mut p, &[IAC, DO, OPT_TTYPE]);
    let mut input = vec![IAC, SB, OPT_TTYPE, TTYPE_SEND];
    input.extend(std::iter::repeat_n(b'x', MAX_SUBNEGOTIATION * 4));
    input.extend([IAC, SE]);
    let (data, reply) = feed_all(&mut p, &input);
    assert!(data.is_empty() && reply.is_empty());
    assert!(p.sub.capacity() < MAX_SUBNEGOTIATION * 4);
    let (data, reply) = feed_all(&mut p, b"ok");
    assert_eq!(data, b"ok");
    assert!(reply.is_empty());
}

#[test]
fn iac_iac_inside_subnegotiation_is_data_and_does_not_end_it() {
    let mut p = parser();
    feed_all(&mut p, &[IAC, DO, OPT_TTYPE]);
    let (data, reply) = feed_all(&mut p, &[IAC, SB, 77, IAC, IAC, 1, IAC, SE, b'z']);
    assert_eq!(data, b"z");
    assert!(reply.is_empty());
}

#[test]
fn a_command_inside_a_subnegotiation_aborts_it() {
    let mut p = parser();
    let (data, reply) = feed_all(&mut p, &[IAC, SB, 77, 1, IAC, DO, OPT_NAWS, b'a']);
    assert_eq!(data, b"a");
    assert_eq!(
        reply,
        [
            IAC, WILL, OPT_NAWS, IAC, SB, OPT_NAWS, 0, 80, 0, 24, IAC, SE
        ]
    );
}

#[test]
fn simple_commands_are_ignored() {
    let (data, reply) = feed_all(&mut parser(), &[b'a', IAC, NOP, b'b', IAC, 249, b'c']);
    assert_eq!(data, b"abc");
    assert!(reply.is_empty());
}

#[test]
fn byte_by_byte_equals_all_at_once() {
    let mut stream = Vec::new();
    stream.extend(b"banner\r\0 text");
    stream.extend([IAC, WILL, OPT_ECHO, IAC, DO, OPT_TTYPE, IAC, DO, OPT_NAWS]);
    stream.extend([
        IAC, DO, 99, IAC, WILL, 98, IAC, DO, OPT_SGA, IAC, WILL, OPT_SGA,
    ]);
    stream.extend([b'x', IAC, IAC, b'y', IAC, NOP, b'\r', 0, b'!']);
    stream.extend([IAC, SB, OPT_TTYPE, TTYPE_SEND, IAC, SE]);
    stream.extend([IAC, SB, 55, 1, IAC, IAC, 2, IAC, SE]);
    stream.extend([IAC, WONT, OPT_ECHO, IAC, DONT, OPT_NAWS, b'e', b'n', b'd']);

    let whole = feed_all(&mut parser(), &stream);
    let bytewise = feed_bytewise(&mut parser(), &stream);
    assert_eq!(whole, bytewise);
    assert!(whole.0.starts_with(b"banner\r text"));
    assert!(whole.0.ends_with(b"end"));

    // E em qualquer ponto de corte.
    for cut in 0..stream.len() {
        let mut p = parser();
        let (mut data, mut reply) = (Vec::new(), Vec::new());
        p.feed(&stream[..cut], &mut data, &mut reply);
        p.feed(&stream[cut..], &mut data, &mut reply);
        assert_eq!((data, reply), whole, "corte em {cut}");
    }
}

#[test]
fn crlf_split_by_the_network_is_not_confused() {
    let mut p = parser();
    let (mut data, mut reply) = (Vec::new(), Vec::new());
    for part in [&b"a\r"[..], &b"\0"[..], &b"b\r"[..], &b"\nc"[..]] {
        p.feed(part, &mut data, &mut reply);
    }
    assert_eq!(data, b"a\rb\r\nc");
}

fn encoded(p: &Parser, input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    p.encode(input, &mut out);
    out
}

#[test]
fn enter_goes_out_as_cr_nul() {
    assert_eq!(encoded(&parser(), b"ls\r"), b"ls\r\0");
}

#[test]
fn glued_crlf_is_a_single_line_break() {
    assert_eq!(encoded(&parser(), b"a\r\nb\r\n"), b"a\r\nb\r\n");
}

#[test]
fn bare_lf_and_text_are_untouched() {
    assert_eq!(encoded(&parser(), b"a\nb"), b"a\nb");
}

#[test]
fn outgoing_255_is_doubled() {
    assert_eq!(encoded(&parser(), &[1, 255, 2]), [1, 255, 255, 2]);
}

#[test]
fn enter_is_a_bare_cr_in_binary_mode() {
    let mut p = parser();
    feed_all(&mut p, &[IAC, DO, OPT_BINARY]);
    assert!(p.us_on(OPT_BINARY));
    assert_eq!(encoded(&p, b"ls\r"), b"ls\r");
    assert_eq!(encoded(&p, &[255]), [255, 255]);
}
