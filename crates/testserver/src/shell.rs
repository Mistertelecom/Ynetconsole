//! Shell falso dos servidores de laboratório: só lógica de texto, sem rede,
//! para ser compartilhada por SSH e (depois) Telnet.

/// Prompt mostrado depois de cada comando.
pub const PROMPT: &str = "lab> ";

/// Texto mostrado ao abrir a sessão.
pub const BANNER: &str = "Ynetconsole lab\r\n";

/// Tamanho exato, em bytes, de cada linha de `flood` (com o CRLF).
pub const FLOOD_LINE_LEN: usize = 64;

/// Linha número `index` do comando `flood`: sempre `FLOOD_LINE_LEN` bytes.
pub fn flood_line(index: usize) -> String {
    let head = format!("flood {index:08} ");
    let fill = FLOOD_LINE_LEN - head.len() - 2;
    format!("{head}{}\r\n", ".".repeat(fill))
}

/// O que o shell pede ao servidor, em ordem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Bytes para o terminal.
    Output(Vec<u8>),
    /// `n` linhas de `flood_line`, enviadas respeitando a contrapressão.
    Flood(usize),
    /// Encerra a sessão com `exit-status` 0.
    Exit,
    /// Derruba o TCP sem encerrar a sessão.
    Drop,
}

/// Estado de uma sessão: tamanho do terminal e linha em edição.
#[derive(Debug)]
pub struct Shell {
    cols: u32,
    rows: u32,
    line: Vec<u8>,
    last_was_cr: bool,
}

impl Shell {
    pub fn new(cols: u32, rows: u32) -> Self {
        Self {
            cols,
            rows,
            line: Vec::new(),
            last_was_cr: false,
        }
    }

    pub fn resize(&mut self, cols: u32, rows: u32) {
        self.cols = cols;
        self.rows = rows;
    }

    /// Banner seguido do primeiro prompt.
    pub fn greeting() -> Vec<Action> {
        vec![Action::Output(format!("{BANNER}{PROMPT}").into_bytes())]
    }

    /// Processa o que o usuário digitou: ecoa e executa as linhas completas.
    pub fn feed(&mut self, input: &[u8]) -> Vec<Action> {
        let mut out = Vec::new();
        let mut actions = Vec::new();
        for &byte in input {
            match byte {
                b'\r' | b'\n' => {
                    if byte == b'\n' && self.last_was_cr {
                        self.last_was_cr = false;
                        continue;
                    }
                    self.last_was_cr = byte == b'\r';
                    out.extend_from_slice(b"\r\n");
                    let line = String::from_utf8_lossy(&self.line).into_owned();
                    self.line.clear();
                    self.run(line.trim(), &mut out, &mut actions);
                }
                0x7f | 0x08 => {
                    self.last_was_cr = false;
                    if self.line.pop().is_some() {
                        out.extend_from_slice(b"\x08 \x08");
                    }
                }
                0x03 => {
                    self.last_was_cr = false;
                    self.line.clear();
                    out.extend_from_slice(format!("^C\r\n{PROMPT}").as_bytes());
                }
                _ => {
                    self.last_was_cr = false;
                    self.line.push(byte);
                    out.push(byte);
                }
            }
        }
        flush(&mut out, &mut actions);
        actions
    }

    fn run(&self, line: &str, out: &mut Vec<u8>, actions: &mut Vec<Action>) {
        let (command, argument) = match line.split_once(char::is_whitespace) {
            Some((command, argument)) => (command, argument.trim()),
            None => (line, ""),
        };
        match command {
            "" => {}
            "echo" => out.extend_from_slice(format!("{argument}\r\n").as_bytes()),
            "size" => {
                out.extend_from_slice(format!("{}x{}\r\n", self.cols, self.rows).as_bytes());
            }
            "flood" => match argument.parse::<usize>() {
                Ok(count) => {
                    flush(out, actions);
                    actions.push(Action::Flood(count));
                }
                Err(_) => out.extend_from_slice(b"uso: flood N\r\n"),
            },
            "exit" => {
                flush(out, actions);
                actions.push(Action::Exit);
                return;
            }
            "drop" => {
                flush(out, actions);
                actions.push(Action::Drop);
                return;
            }
            other => {
                out.extend_from_slice(format!("comando desconhecido: {other}\r\n").as_bytes());
            }
        }
        out.extend_from_slice(PROMPT.as_bytes());
    }
}

fn flush(out: &mut Vec<u8>, actions: &mut Vec<Action>) {
    if !out.is_empty() {
        actions.push(Action::Output(std::mem::take(out)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(actions: &[Action]) -> String {
        actions
            .iter()
            .map(|a| match a {
                Action::Output(bytes) => String::from_utf8_lossy(bytes).into_owned(),
                other => format!("<{other:?}>"),
            })
            .collect()
    }

    #[test]
    fn echoes_typing_and_runs_echo() {
        let mut shell = Shell::new(80, 24);
        assert_eq!(text(&shell.feed(b"echo oi")), "echo oi");
        assert_eq!(text(&shell.feed(b"\r")), "\r\noi\r\nlab> ");
    }

    #[test]
    fn crlf_counts_once() {
        let mut shell = Shell::new(80, 24);
        let out = text(&shell.feed(b"size\r\n"));
        assert_eq!(out, "size\r\n80x24\r\nlab> ");
    }

    #[test]
    fn size_follows_resize() {
        let mut shell = Shell::new(80, 24);
        shell.resize(132, 50);
        assert!(text(&shell.feed(b"size\r")).contains("132x50"));
    }

    #[test]
    fn flood_exit_and_drop_become_actions() {
        let mut shell = Shell::new(80, 24);
        let actions = shell.feed(b"flood 3\r");
        // O prompt volta depois das linhas do flood.
        assert_eq!(
            actions.last(),
            Some(&Action::Output(PROMPT.as_bytes().to_vec()))
        );
        assert!(actions.contains(&Action::Flood(3)));
        assert_eq!(shell.feed(b"exit\r").last(), Some(&Action::Exit));
        assert_eq!(shell.feed(b"drop\r").last(), Some(&Action::Drop));
    }

    #[test]
    fn flood_lines_have_fixed_length() {
        assert_eq!(flood_line(0).len(), FLOOD_LINE_LEN);
        assert_eq!(flood_line(12_345_678).len(), FLOOD_LINE_LEN);
    }

    #[test]
    fn backspace_edits_the_line() {
        let mut shell = Shell::new(80, 24);
        let out = text(&shell.feed(b"echox\x7f hi\r"));
        assert!(out.contains("\r\nhi\r\n"), "{out:?}");
    }
}
