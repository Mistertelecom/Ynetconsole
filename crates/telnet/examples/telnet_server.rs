//! Servidor Telnet de laboratório, para testar o Ynetconsole à mão.
//!
//! ```text
//! cargo run -p ynetconsole-telnet --example telnet_server -- 2323
//! ```
//!
//! Escuta só em 127.0.0.1 (porta no primeiro argumento, padrão 2323), negocia
//! ECHO/SGA e pede NAWS e TTYPE, pede `login:`/`password:` (lab/lab) e mostra
//! o prompt `lab> `. Comandos: `size` (NAWS e terminal recebidos), `flood N`
//! (N linhas de saída, para ver a contrapressão), `exit`.

use std::io;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const OPT_ECHO: u8 = 1;
const OPT_SGA: u8 = 3;
const OPT_TTYPE: u8 = 24;
const OPT_NAWS: u8 = 31;

const USER: &str = "lab";
const PASSWORD: &str = "lab";
const PROMPT: &str = "lab> ";
const MAX_FLOOD: usize = 10_000_000;
const MAX_ATTEMPTS: u8 = 3;

#[tokio::main]
async fn main() -> io::Result<()> {
    let port: u16 = match std::env::args().nth(1) {
        Some(arg) => arg.parse().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("porta inválida: {arg}"),
            )
        })?,
        None => 2323,
    };
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    eprintln!(
        "servidor de laboratório em {} (usuário e senha: lab)",
        listener.local_addr()?
    );
    loop {
        let (stream, peer) = listener.accept().await?;
        eprintln!("conexão de {peer}");
        tokio::spawn(async move {
            if let Err(e) = serve(stream).await {
                eprintln!("{peer}: {e}");
            }
            eprintln!("{peer}: encerrada");
        });
    }
}

#[derive(Clone, Copy)]
enum Mode {
    User,
    Password,
    Shell,
}

#[derive(Clone, Copy)]
enum Wire {
    Data,
    Iac,
    Negotiate,
    Sub,
    SubIac,
}

/// Separa o que é texto do que é comando Telnet e guarda NAWS e TTYPE.
struct Decoder {
    state: Wire,
    sub: Vec<u8>,
    naws: Option<(u16, u16)>,
    terminal: Option<String>,
}

impl Decoder {
    fn feed(&mut self, input: &[u8]) -> Vec<u8> {
        let mut text = Vec::new();
        for &b in input {
            match self.state {
                Wire::Data => {
                    if b == IAC {
                        self.state = Wire::Iac;
                    } else {
                        text.push(b);
                    }
                }
                Wire::Iac => match b {
                    IAC => {
                        text.push(IAC);
                        self.state = Wire::Data;
                    }
                    WILL | WONT | DO | DONT => self.state = Wire::Negotiate,
                    SB => {
                        self.sub.clear();
                        self.state = Wire::Sub;
                    }
                    _ => self.state = Wire::Data,
                },
                Wire::Negotiate => self.state = Wire::Data,
                Wire::Sub => {
                    if b == IAC {
                        self.state = Wire::SubIac;
                    } else if self.sub.len() < 256 {
                        self.sub.push(b);
                    }
                }
                Wire::SubIac => match b {
                    SE => {
                        self.finish_sub();
                        self.state = Wire::Data;
                    }
                    IAC => {
                        if self.sub.len() < 256 {
                            self.sub.push(IAC);
                        }
                        self.state = Wire::Sub;
                    }
                    _ => self.state = Wire::Data,
                },
            }
        }
        text
    }

    fn finish_sub(&mut self) {
        match self.sub.as_slice() {
            [OPT_NAWS, c_hi, c_lo, r_hi, r_lo] => {
                self.naws = Some((
                    u16::from_be_bytes([*c_hi, *c_lo]),
                    u16::from_be_bytes([*r_hi, *r_lo]),
                ));
            }
            [OPT_TTYPE, 0, name @ ..] => {
                self.terminal = Some(String::from_utf8_lossy(name).into_owned());
            }
            _ => {}
        }
    }
}

async fn serve(mut stream: TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    // Eco e modo caractere por conta do servidor; pede tamanho e terminal.
    stream
        .write_all(&[
            IAC, WILL, OPT_ECHO, IAC, WILL, OPT_SGA, IAC, DO, OPT_NAWS, IAC, DO, OPT_TTYPE,
        ])
        .await?;
    stream
        .write_all(b"\r\nYnetconsole lab server\r\n\r\nlogin: ")
        .await?;

    let mut decoder = Decoder {
        state: Wire::Data,
        sub: Vec::new(),
        naws: None,
        terminal: None,
    };
    let mut mode = Mode::User;
    let mut user = String::new();
    let mut attempts = 0u8;
    let mut line: Vec<u8> = Vec::new();
    // Depois de CR, o LF ou NUL que vem junto não é outra linha.
    let mut after_cr = false;
    let mut buf = [0u8; 4096];

    loop {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            return Ok(());
        }
        for b in decoder.feed(&buf[..n]) {
            let skip = after_cr && (b == b'\n' || b == 0);
            after_cr = b == b'\r';
            if skip {
                continue;
            }
            match b {
                b'\r' | b'\n' => {
                    stream.write_all(b"\r\n").await?;
                    let text = String::from_utf8_lossy(&line).into_owned();
                    line.clear();
                    match mode {
                        Mode::User => {
                            user = text;
                            mode = Mode::Password;
                            stream.write_all(b"password: ").await?;
                        }
                        Mode::Password => {
                            if user == USER && text == PASSWORD {
                                mode = Mode::Shell;
                                stream.write_all(PROMPT.as_bytes()).await?;
                            } else {
                                attempts += 1;
                                stream.write_all(b"Login incorrect\r\n").await?;
                                if attempts >= MAX_ATTEMPTS {
                                    return Ok(());
                                }
                                mode = Mode::User;
                                stream.write_all(b"login: ").await?;
                            }
                        }
                        Mode::Shell => {
                            if !run_command(&mut stream, &decoder, text.trim()).await? {
                                return Ok(());
                            }
                            stream.write_all(PROMPT.as_bytes()).await?;
                        }
                    }
                }
                0x7f | 0x08 => {
                    if line.pop().is_some() && !matches!(mode, Mode::Password) {
                        stream.write_all(b"\x08 \x08").await?;
                    }
                }
                0x03 => {
                    line.clear();
                    stream.write_all(b"^C\r\n").await?;
                    match mode {
                        Mode::User | Mode::Password => {
                            mode = Mode::User;
                            stream.write_all(b"login: ").await?;
                        }
                        Mode::Shell => stream.write_all(PROMPT.as_bytes()).await?,
                    }
                }
                0x20..=0x7e | 0x80..=0xfe if line.len() < 1024 => {
                    line.push(b);
                    // A senha não é ecoada.
                    if !matches!(mode, Mode::Password) {
                        stream.write_all(&[b]).await?;
                    }
                }
                _ => {}
            }
        }
    }
}

/// Executa um comando; `false` encerra a sessão.
async fn run_command(stream: &mut TcpStream, decoder: &Decoder, command: &str) -> io::Result<bool> {
    let mut words = command.split_whitespace();
    match words.next() {
        None => {}
        Some("exit" | "quit") => {
            stream.write_all(b"ate logo\r\n").await?;
            return Ok(false);
        }
        Some("size") => {
            let size = match decoder.naws {
                Some((cols, rows)) => format!("NAWS: {cols}x{rows}"),
                None => "NAWS: nenhum recebido".to_owned(),
            };
            let terminal = decoder.terminal.as_deref().unwrap_or("desconhecido");
            stream
                .write_all(format!("{size} (terminal: {terminal})\r\n").as_bytes())
                .await?;
        }
        Some("flood") => match words.next().and_then(|n| n.parse::<usize>().ok()) {
            Some(count) if count <= MAX_FLOOD => {
                let mut block = String::new();
                for i in 1..=count {
                    block.push_str(&format!("linha {i:07} {}\r\n", "x".repeat(60)));
                    if i % 64 == 0 {
                        stream.write_all(block.as_bytes()).await?;
                        block.clear();
                    }
                }
                stream.write_all(block.as_bytes()).await?;
                stream
                    .write_all(format!("fim: {count} linhas\r\n").as_bytes())
                    .await?;
            }
            _ => {
                stream
                    .write_all(format!("uso: flood N (N até {MAX_FLOOD})\r\n").as_bytes())
                    .await?;
            }
        },
        Some(other) => {
            stream
                .write_all(format!("comando desconhecido: {other}\r\n").as_bytes())
                .await?;
        }
    }
    Ok(true)
}
