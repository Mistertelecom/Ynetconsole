//! Configuração do cliente `russh`: algoritmos, keepalive e o desempate da chave do servidor.

use std::borrow::Cow;
use std::time::Duration;

use russh::client::Config;
use russh::keys::{Algorithm, PublicKey};
use russh::{Preferred, cipher, kex, mac};
use ynetconsole_transport::ConnectParams;

/// Keepalives sem resposta até a conexão ser dada como perdida.
const KEEPALIVE_MAX: usize = 3;

pub(crate) fn client_config(params: &ConnectParams, known: Option<&PublicKey>) -> Config {
    let mut config = Config::default();
    config.preferred = preferred(params.legacy_algorithms, known.map(PublicKey::algorithm));
    config.keepalive_interval = params
        .keepalive
        .filter(|interval| *interval > Duration::ZERO);
    config.keepalive_max = KEEPALIVE_MAX;
    config.inactivity_timeout = None;
    config.nodelay = true;
    config
}

/// Listas de algoritmos preferidos.
///
/// O conjunto padrão do `russh` já exclui CBC, SHA-1 e DH group1, mas inclui
/// `ssh-rsa` (SHA-1) como chave do servidor: aqui ele só entra no modo legado.
/// Com `known`, a família da chave já confiada vai primeiro, para o servidor
/// apresentar a mesma chave de sempre mesmo que hoje prefira outro algoritmo.
pub(crate) fn preferred(legacy: bool, known: Option<Algorithm>) -> Preferred {
    let mut preferred = Preferred::DEFAULT;

    let mut keys: Vec<Algorithm> = preferred
        .key
        .iter()
        .filter(|algorithm| !matches!(algorithm, Algorithm::Rsa { hash: None }))
        .cloned()
        .collect();
    if legacy {
        keys.push(Algorithm::Rsa { hash: None });
    }
    if let Some(known) = known {
        let known_is_rsa = matches!(known, Algorithm::Rsa { .. });
        let (mut first, rest): (Vec<_>, Vec<_>) = keys.into_iter().partition(|algorithm| {
            if known_is_rsa {
                matches!(algorithm, Algorithm::Rsa { .. })
            } else {
                *algorithm == known
            }
        });
        first.extend(rest);
        keys = first;
    }
    preferred.key = Cow::Owned(keys);

    if legacy {
        let mut kexes = preferred.kex.to_vec();
        kexes.extend([kex::DH_G14_SHA1, kex::DH_GEX_SHA1, kex::DH_G1_SHA1]);
        preferred.kex = Cow::Owned(kexes);

        let mut ciphers = preferred.cipher.to_vec();
        ciphers.extend([
            cipher::AES_128_CBC,
            cipher::AES_192_CBC,
            cipher::AES_256_CBC,
            cipher::TRIPLE_DES_CBC,
        ]);
        preferred.cipher = Cow::Owned(ciphers);

        let mut macs = preferred.mac.to_vec();
        macs.extend([mac::HMAC_SHA1, mac::HMAC_SHA1_ETM]);
        preferred.mac = Cow::Owned(macs);
    }
    preferred
}

#[cfg(test)]
mod tests {
    use russh::keys::{EcdsaCurve, HashAlg};

    use super::*;

    fn names<T: AsRef<str> + Clone>(list: &[T]) -> Vec<String> {
        list.iter().map(|n| n.as_ref().to_owned()).collect()
    }

    #[test]
    fn safe_set_has_no_legacy_algorithms() {
        let p = preferred(false, None);
        let kex = names(&p.kex);
        assert!(kex.iter().all(|n| !n.contains("sha1")), "{kex:?}");
        let ciphers = names(&p.cipher);
        assert!(ciphers.iter().all(|n| !n.contains("cbc")), "{ciphers:?}");
        assert!(names(&p.mac).iter().all(|n| !n.contains("sha1")));
        assert!(!p.key.contains(&Algorithm::Rsa { hash: None }));
    }

    #[test]
    fn legacy_is_appended_at_the_end() {
        let safe = preferred(false, None);
        let legacy = preferred(true, None);
        assert_eq!(legacy.kex[..safe.kex.len()], safe.kex[..]);
        assert_eq!(legacy.cipher[..safe.cipher.len()], safe.cipher[..]);
        assert_eq!(legacy.mac[..safe.mac.len()], safe.mac[..]);
        let kex = names(&legacy.kex);
        for wanted in [
            "diffie-hellman-group1-sha1",
            "diffie-hellman-group14-sha1",
            "diffie-hellman-group-exchange-sha1",
        ] {
            assert!(kex.iter().any(|n| n == wanted), "{wanted}");
        }
        let ciphers = names(&legacy.cipher);
        assert!(ciphers.iter().any(|n| n == "aes128-cbc"));
        assert!(ciphers.iter().any(|n| n == "3des-cbc"));
        assert!(names(&legacy.mac).iter().any(|n| n == "hmac-sha1"));
        assert_eq!(legacy.key.last(), Some(&Algorithm::Rsa { hash: None }));
    }

    #[test]
    fn known_key_algorithm_goes_first() {
        let ecdsa = Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP256,
        };
        let p = preferred(false, Some(ecdsa.clone()));
        assert_eq!(p.key.first(), Some(&ecdsa));
        assert!(p.key.contains(&Algorithm::Ed25519));
    }

    #[test]
    fn known_rsa_brings_all_sha2_variants_first() {
        let p = preferred(false, Some(Algorithm::Rsa { hash: None }));
        assert_eq!(
            p.key[..2],
            [
                Algorithm::Rsa {
                    hash: Some(HashAlg::Sha512)
                },
                Algorithm::Rsa {
                    hash: Some(HashAlg::Sha256)
                }
            ]
        );
    }
}
