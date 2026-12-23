//! O idioma é um estado do processo: este binário tem um único teste para que
//! nada mais mude a preferência enquanto ele roda.

#![allow(clippy::unwrap_used)]

use ynetconsole_core::{CoreError, Language, Settings, english, pick, set_language};

fn scrollback_error() -> String {
    let settings = Settings {
        scrollback_lines: 1,
        ..Settings::default()
    };
    settings.validated().unwrap_err().to_string()
}

#[test]
fn messages_follow_the_current_language() {
    set_language(Language::En, "pt-BR");
    assert!(english());
    assert_eq!(
        scrollback_error(),
        "Scrollback lines must be between 100 and 100000"
    );
    assert_eq!(
        CoreError::NotFound("Dispositivo").to_string(),
        "Device not found"
    );
    assert_eq!(pick("Fechar", "Close"), "Close");

    set_language(Language::Pt, "en-US");
    assert!(!english());
    assert_eq!(
        scrollback_error(),
        "Linhas de histórico deve ficar entre 100 e 100000"
    );
    assert_eq!(
        CoreError::NotFound("Dispositivo").to_string(),
        "Dispositivo não encontrado"
    );

    // Automático segue o idioma do sistema: português só para `pt*`.
    set_language(Language::Auto, "en_US.UTF-8");
    assert!(english());
    set_language(Language::Auto, "pt-BR");
    assert!(!english());
}
