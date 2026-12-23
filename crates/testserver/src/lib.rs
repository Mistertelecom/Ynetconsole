//! Servidores de laboratório para testar o Ynetconsole sem equipamento real.
//!
//! Só escutam em loopback e aceitam credenciais fixas: nunca exponha em rede.
//! Hoje há o servidor SSH ([`spawn_ssh`]); o Telnet virá depois e reaproveita
//! o shell falso de [`shell`].

pub mod shell;
mod ssh;

pub use ssh::{
    Options, Server, generate_ed25519, private_openssh, public_openssh, spawn_ssh, spawn_ssh_on,
};
