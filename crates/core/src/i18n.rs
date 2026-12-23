//! Idioma das mensagens mostradas ao usuário: português ou inglês.
//!
//! É um estado do processo: o aplicativo o define na abertura e quando o
//! usuário troca a preferência. Sem definição, vale o português.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

/// Preferência salva; `Auto` segue o sistema operacional.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    Pt,
    En,
}

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// `system` é a etiqueta de idioma do sistema (`pt-BR`, `en_US.UTF-8`…).
/// Qualquer idioma que não seja português usa inglês.
pub fn set_language(preference: Language, system: &str) {
    let english = match preference {
        Language::Auto => !system.to_ascii_lowercase().starts_with("pt"),
        Language::Pt => false,
        Language::En => true,
    };
    ENGLISH.store(english, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Texto fixo no idioma atual.
pub fn pick(pt: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { pt }
}

/// `format!` no idioma atual: `tr!("Porta {port}", "Port {port}")`.
/// Para texto sem argumentos e `&'static str`, use [`pick`].
#[macro_export]
macro_rules! tr {
    ($pt:literal, $en:literal $(, $($arg:tt)*)?) => {
        if $crate::english() {
            format!($en $(, $($arg)*)?)
        } else {
            format!($pt $(, $($arg)*)?)
        }
    };
}
