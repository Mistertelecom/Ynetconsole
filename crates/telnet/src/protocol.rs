//! Máquina de estados do protocolo Telnet (RFC 854, 855 e 1143), sem E/S.
//!
//! Recebe bytes em pedaços de qualquer tamanho (inclusive um por vez) e
//! devolve o que vai para o terminal e o que deve voltar ao equipamento.

use ynetconsole_transport::TerminalSize;

pub(crate) const IAC: u8 = 255;
pub(crate) const DONT: u8 = 254;
pub(crate) const DO: u8 = 253;
pub(crate) const WONT: u8 = 252;
pub(crate) const WILL: u8 = 251;
pub(crate) const SB: u8 = 250;
pub(crate) const NOP: u8 = 241;
pub(crate) const SE: u8 = 240;

const CR: u8 = b'\r';
const LF: u8 = b'\n';

pub(crate) const OPT_BINARY: u8 = 0;
pub(crate) const OPT_ECHO: u8 = 1;
pub(crate) const OPT_SGA: u8 = 3;
pub(crate) const OPT_TTYPE: u8 = 24;
pub(crate) const OPT_NAWS: u8 = 31;

const TTYPE_IS: u8 = 0;
const TTYPE_SEND: u8 = 1;

/// Tamanho máximo aceito para uma subnegociação; o excedente é descartado.
pub(crate) const MAX_SUBNEGOTIATION: usize = 256;

/// Estado de uma opção de um dos lados (RFC 1143, sem os estados de espera:
/// o cliente nunca toma a iniciativa de pedir uma opção).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Q {
    No,
    /// Recusada por nós; repetições do mesmo pedido não são respondidas de
    /// novo, o que impede laços com um equipamento teimoso.
    Refused,
    Yes,
}

#[derive(Debug, Clone, Copy)]
enum State {
    Data,
    Iac,
    Negotiate(u8),
    Sub,
    SubIac,
}

#[derive(Debug)]
pub(crate) struct Parser {
    state: State,
    sub: Vec<u8>,
    sub_overflow: bool,
    /// O que o equipamento faz (WILL/WONT).
    him: [Q; 256],
    /// O que nós fazemos (DO/DONT).
    us: [Q; 256],
    after_cr: bool,
    terminal_type: Vec<u8>,
    size: TerminalSize,
}

fn accepts_him(opt: u8) -> bool {
    matches!(opt, OPT_BINARY | OPT_ECHO | OPT_SGA)
}

fn accepts_us(opt: u8) -> bool {
    matches!(opt, OPT_BINARY | OPT_SGA | OPT_TTYPE | OPT_NAWS)
}

fn index(opt: u8) -> usize {
    usize::from(opt)
}

impl Parser {
    pub(crate) fn new(terminal_type: &str, size: TerminalSize) -> Self {
        // O nome do terminal vai dentro de uma subnegociação: só ASCII visível.
        let mut name: Vec<u8> = terminal_type
            .bytes()
            .filter(|b| (0x20..0x7f).contains(b))
            .collect();
        if name.is_empty() {
            name = b"UNKNOWN".to_vec();
        }
        Self {
            state: State::Data,
            sub: Vec::new(),
            sub_overflow: false,
            him: [Q::No; 256],
            us: [Q::No; 256],
            after_cr: false,
            terminal_type: name,
            size,
        }
    }

    /// Processa bytes vindos do equipamento. `data` recebe o que é texto para
    /// o terminal; `reply` recebe o que deve ser enviado de volta.
    pub(crate) fn feed(&mut self, input: &[u8], data: &mut Vec<u8>, reply: &mut Vec<u8>) {
        for &b in input {
            self.step(b, data, reply);
        }
    }

    fn step(&mut self, b: u8, data: &mut Vec<u8>, reply: &mut Vec<u8>) {
        match self.state {
            State::Data => {
                if b == IAC {
                    self.state = State::Iac;
                } else {
                    self.push_data(b, data);
                }
            }
            State::Iac => self.after_iac(b, data),
            State::Negotiate(verb) => {
                self.state = State::Data;
                self.negotiate(verb, b, reply);
            }
            State::Sub => {
                if b == IAC {
                    self.state = State::SubIac;
                } else {
                    self.push_sub(b);
                }
            }
            State::SubIac => match b {
                SE => {
                    self.state = State::Data;
                    self.finish_sub(reply);
                }
                IAC => {
                    self.push_sub(IAC);
                    self.state = State::Sub;
                }
                // Outro comando no meio da subnegociação: ela terminou mal;
                // descarta e trata o comando normalmente.
                _ => {
                    self.sub.clear();
                    self.state = State::Iac;
                    self.after_iac(b, data);
                }
            },
        }
    }

    fn after_iac(&mut self, b: u8, data: &mut Vec<u8>) {
        match b {
            IAC => {
                self.state = State::Data;
                self.after_cr = false;
                data.push(IAC);
            }
            WILL | WONT | DO | DONT => self.state = State::Negotiate(b),
            SB => {
                self.sub.clear();
                self.sub_overflow = false;
                self.state = State::Sub;
            }
            // NOP, DM, BRK, IP, AO, AYT, EC, EL, GA: nada a fazer num terminal.
            _ => self.state = State::Data,
        }
    }

    fn push_data(&mut self, b: u8, data: &mut Vec<u8>) {
        // CR NUL é um CR sozinho; o NUL é só enchimento (fora do modo binário).
        if b == 0 && self.after_cr && self.him[index(OPT_BINARY)] != Q::Yes {
            self.after_cr = false;
            return;
        }
        self.after_cr = b == CR;
        data.push(b);
    }

    fn push_sub(&mut self, b: u8) {
        if self.sub.len() < MAX_SUBNEGOTIATION {
            self.sub.push(b);
        } else {
            self.sub_overflow = true;
        }
    }

    fn negotiate(&mut self, verb: u8, opt: u8, reply: &mut Vec<u8>) {
        let i = index(opt);
        match verb {
            WILL => match self.him[i] {
                Q::No if accepts_him(opt) => {
                    self.him[i] = Q::Yes;
                    reply.extend([IAC, DO, opt]);
                }
                Q::No => {
                    self.him[i] = Q::Refused;
                    reply.extend([IAC, DONT, opt]);
                }
                Q::Refused | Q::Yes => {}
            },
            WONT if self.him[i] == Q::Yes => {
                self.him[i] = Q::No;
                reply.extend([IAC, DONT, opt]);
            }
            DO => match self.us[i] {
                Q::No if accepts_us(opt) => {
                    self.us[i] = Q::Yes;
                    reply.extend([IAC, WILL, opt]);
                    if opt == OPT_NAWS {
                        self.write_naws(reply);
                    }
                }
                Q::No => {
                    self.us[i] = Q::Refused;
                    reply.extend([IAC, WONT, opt]);
                }
                Q::Refused | Q::Yes => {}
            },
            DONT if self.us[i] == Q::Yes => {
                self.us[i] = Q::No;
                reply.extend([IAC, WONT, opt]);
            }
            _ => {}
        }
        tracing::debug!(verb, opt, "negociação telnet");
    }

    fn finish_sub(&mut self, reply: &mut Vec<u8>) {
        if self.sub_overflow {
            self.sub.clear();
            return;
        }
        if self.sub.first() == Some(&OPT_TTYPE)
            && self.sub.get(1) == Some(&TTYPE_SEND)
            && self.us[index(OPT_TTYPE)] == Q::Yes
        {
            reply.extend([IAC, SB, OPT_TTYPE, TTYPE_IS]);
            reply.extend(&self.terminal_type);
            reply.extend([IAC, SE]);
        }
        self.sub.clear();
    }

    fn write_naws(&self, out: &mut Vec<u8>) {
        out.extend([IAC, SB, OPT_NAWS]);
        let [c_hi, c_lo] = self.size.cols.to_be_bytes();
        let [r_hi, r_lo] = self.size.rows.to_be_bytes();
        for b in [c_hi, c_lo, r_hi, r_lo] {
            if b == IAC {
                out.push(IAC);
            }
            out.push(b);
        }
        out.extend([IAC, SE]);
    }

    /// Novo tamanho do terminal; só é enviado se o equipamento pediu NAWS.
    pub(crate) fn resize(&mut self, size: TerminalSize, out: &mut Vec<u8>) {
        self.size = size;
        if self.us[index(OPT_NAWS)] == Q::Yes {
            self.write_naws(out);
        }
    }

    /// Converte o que o usuário digitou para o fio: escapa 255 e, fora do modo
    /// binário, manda Enter como CR NUL (`\r\n` colado continua CR LF).
    pub(crate) fn encode(&self, input: &[u8], out: &mut Vec<u8>) {
        let binary = self.us[index(OPT_BINARY)] == Q::Yes;
        let mut i = 0;
        while i < input.len() {
            let b = input[i];
            i += 1;
            match b {
                IAC => out.extend([IAC, IAC]),
                CR if !binary => {
                    out.push(CR);
                    if input.get(i) == Some(&LF) {
                        out.push(LF);
                        i += 1;
                    } else {
                        out.push(0);
                    }
                }
                _ => out.push(b),
            }
        }
    }

    #[cfg(test)]
    fn him_on(&self, opt: u8) -> bool {
        self.him[index(opt)] == Q::Yes
    }

    #[cfg(test)]
    fn us_on(&self, opt: u8) -> bool {
        self.us[index(opt)] == Q::Yes
    }
}

#[cfg(test)]
mod tests;
