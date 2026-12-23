//! Regras de validação compartilhadas pelos formulários.

use std::net::IpAddr;

use crate::{CoreError, Result, Secret, pick, tr};

/// O cofre do Windows guarda até 2 560 bytes (UTF-16) por item.
pub const MAX_SECRET_CHARS: usize = 1024;

/// Texto de uma linha: aparado, sem caracteres de controle e com tamanho limitado.
pub fn line(field: &'static str, label: &str, value: &str, max: usize) -> Result<String> {
    let value = value.trim();
    if value.chars().count() > max {
        return Err(CoreError::validation(
            field,
            tr!(
                "{label}: no máximo {max} caracteres",
                "{label}: at most {max} characters"
            ),
        ));
    }
    if value.chars().any(char::is_control) {
        return Err(CoreError::validation(
            field,
            tr!(
                "{label} não pode conter caracteres de controle",
                "{label} cannot contain control characters"
            ),
        ));
    }
    Ok(value.to_owned())
}

pub fn required_line(field: &'static str, label: &str, value: &str, max: usize) -> Result<String> {
    let value = line(field, label, value, max)?;
    if value.is_empty() {
        return Err(CoreError::validation(
            field,
            tr!("Preencha o campo {label}", "Fill in the {label} field"),
        ));
    }
    Ok(value)
}

/// Aceita IPv4, IPv6 (com ou sem colchetes e zona) e hostname (RFC 1123, `_` tolerado).
pub fn host(value: &str) -> Result<String> {
    let value = value.trim();
    let invalid = || {
        CoreError::validation(
            "host",
            pick(
                "Endereço inválido: use um IP ou um hostname",
                "Invalid address: use an IP or a hostname",
            ),
        )
    };
    if value.is_empty() {
        return Err(CoreError::validation(
            "host",
            pick("Informe o IP ou hostname", "Enter the IP or hostname"),
        ));
    }
    let bare = value
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(value);
    let (address, zone) = bare
        .split_once('%')
        .map_or((bare, None), |(a, z)| (a, Some(z)));
    if let Ok(ip) = address.parse::<IpAddr>() {
        let zone_ok = zone.is_none_or(|z| {
            ip.is_ipv6()
                && !z.is_empty()
                && z.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        });
        return zone_ok.then(|| bare.to_owned()).ok_or_else(invalid);
    }
    let name = value.strip_suffix('.').unwrap_or(value);
    let label_ok = |label: &str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    // Só números e pontos é um IPv4 mal digitado (ex.: 10.0.0.300), não um nome.
    let numeric = name.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    if name.len() <= 253 && !numeric && name.split('.').all(label_ok) {
        Ok(value.to_owned())
    } else {
        Err(invalid())
    }
}

pub fn port(value: u32) -> Result<u16> {
    u16::try_from(value)
        .ok()
        .filter(|p| *p != 0)
        .ok_or_else(|| {
            CoreError::validation(
                "port",
                pick(
                    "Porta deve ficar entre 1 e 65535",
                    "Port must be between 1 and 65535",
                ),
            )
        })
}

pub fn range(field: &'static str, label: &str, value: u32, min: u32, max: u32) -> Result<u32> {
    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(CoreError::validation(
            field,
            tr!(
                "{label} deve ficar entre {min} e {max}",
                "{label} must be between {min} and {max}"
            ),
        ))
    }
}

/// Senha vazia significa "não informada".
pub fn secret(value: Option<Secret>) -> Result<Option<Secret>> {
    match value {
        Some(s) if s.is_empty() => Ok(None),
        Some(s) if s.expose().chars().count() > MAX_SECRET_CHARS => Err(CoreError::validation(
            "password",
            tr!(
                "Senha: no máximo {MAX_SECRET_CHARS} caracteres",
                "Password: at most {MAX_SECRET_CHARS} characters"
            ),
        )),
        Some(s) if s.expose().contains('\0') => Err(CoreError::validation(
            "password",
            pick(
                "Senha contém um caractere inválido",
                "Password contains an invalid character",
            ),
        )),
        other => Ok(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_addresses_and_names() {
        for ok in [
            "10.0.0.1",
            "2001:db8::1",
            "[2001:db8::1]",
            "fe80::1%eth0",
            "olt-centro",
            "core_01.provedor.net.br",
            "exemplo.com.",
        ] {
            assert!(host(ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn rejects_bad_hosts() {
        let long = "a".repeat(64);
        for bad in [
            "",
            "   ",
            "10.0.0.300",
            "10.0.0",
            "-inicio.com",
            "fim-.com",
            "com espaço",
            "host;rm -rf /",
            "a..b",
            "10.0.0.1%eth0",
            "ssh://10.0.0.1",
            long.as_str(),
        ] {
            assert!(host(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn port_limits() {
        assert!(port(0).is_err());
        assert!(port(65536).is_err());
        assert_eq!(port(22), Ok(22));
    }

    #[test]
    fn lines_reject_control_characters() {
        assert!(line("name", "Nome", "a\u{1b}[31m", 50).is_err());
        assert!(required_line("name", "Nome", "  ", 50).is_err());
        assert_eq!(line("name", "Nome", "  OLT  ", 50), Ok("OLT".into()));
    }

    #[test]
    fn empty_secret_is_none_and_long_is_refused() {
        assert!(secret(Some(Secret::new(""))).unwrap().is_none());
        assert!(secret(Some(Secret::new("x".repeat(1025)))).is_err());
    }
}
