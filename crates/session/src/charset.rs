//! Equipamentos antigos falam Latin-1; o terminal fala UTF-8.

use encoding_rs::{Decoder, Encoder, EncoderResult, Encoding, UTF_8};

/// Conversão de um fluxo. Para UTF-8 os bytes passam direto.
pub struct Charset {
    codec: Option<(Decoder, Encoder)>,
}

impl Charset {
    pub fn new(label: &str) -> Self {
        let codec = Encoding::for_label(label.as_bytes())
            .filter(|encoding| *encoding != UTF_8)
            .map(|encoding| {
                (
                    encoding.new_decoder_without_bom_handling(),
                    encoding.new_encoder(),
                )
            });
        Self { codec }
    }

    /// Do equipamento para o terminal.
    pub fn decode(&mut self, bytes: &[u8], out: &mut Vec<u8>) {
        let Some((decoder, _)) = &mut self.codec else {
            out.extend_from_slice(bytes);
            return;
        };
        let room = decoder
            .max_utf8_buffer_length(bytes.len())
            .unwrap_or(bytes.len().saturating_mul(3) + 16);
        let mut text = String::with_capacity(room);
        // A capacidade cobre o pior caso, então a entrada toda é consumida.
        let _ = decoder.decode_to_string(bytes, &mut text, false);
        out.extend_from_slice(text.as_bytes());
    }

    /// Do terminal para o equipamento. O que não existe no charset vira `?`.
    pub fn encode(&mut self, bytes: Vec<u8>) -> Vec<u8> {
        let Some((_, encoder)) = &mut self.codec else {
            return bytes;
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut rest: &str = &text;
        let mut out = Vec::with_capacity(rest.len());
        let mut chunk = [0_u8; 1024];
        loop {
            let (result, read, written) =
                encoder.encode_from_utf8_without_replacement(rest, &mut chunk, false);
            out.extend_from_slice(&chunk[..written]);
            rest = &rest[read..];
            match result {
                EncoderResult::InputEmpty => return out,
                EncoderResult::OutputFull => {}
                EncoderResult::Unmappable(_) => out.push(b'?'),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_passes_untouched() {
        let mut charset = Charset::new("utf-8");
        let mut out = Vec::new();
        // Metade de um caractere: quem remonta é o terminal.
        charset.decode(&[0xc3], &mut out);
        assert_eq!(out, [0xc3]);
    }

    #[test]
    fn latin1_converts_both_ways() {
        let mut charset = Charset::new("iso-8859-1");
        let mut out = Vec::new();
        charset.decode(&[b'a', 0xe7, 0xe3], &mut out);
        assert_eq!(out, "açã".as_bytes());
        assert_eq!(charset.encode("çã€→".into()), [0xe7, 0xe3, 0x80, b'?']);
    }
}
