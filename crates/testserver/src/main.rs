//! Servidor de laboratório: `cargo run -p ynetconsole-testserver -- --ssh-port 2222`.
//!
//! Escuta só em 127.0.0.1, com usuário `lab` e senha `lab`.

use std::process::ExitCode;

use ynetconsole_testserver::{Options, spawn_ssh_on};

const USAGE: &str = "uso: ynetconsole-testserver [--ssh-port PORTA]\n\
    \n  --ssh-port PORTA  porta do servidor SSH (padrão 2222; 0 sorteia uma livre)\n";

/// Opções da linha de comando. Um `--telnet-port` entra aqui depois.
struct Args {
    ssh_port: u16,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut parsed = Args { ssh_port: 2222 };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--ssh-port" => {
                let value = args
                    .next()
                    .ok_or("--ssh-port precisa de um número de porta")?;
                parsed.ssh_port = value
                    .parse()
                    .map_err(|_| format!("porta inválida: {value}"))?;
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("argumento desconhecido: {other}")),
        }
    }
    Ok(parsed)
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            if !message.is_empty() {
                eprintln!("erro: {message}");
            }
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    let ssh = match spawn_ssh_on(Options::default(), args.ssh_port).await {
        Ok(server) => server,
        Err(error) => {
            eprintln!("erro: não foi possível abrir o servidor SSH: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "SSH de laboratório em {} (usuário lab, senha lab); só aceita conexões locais",
        ssh.addr
    );
    println!("porta SSH: {}", ssh.addr.port());
    println!("chave do servidor: {}", ssh.host_key_openssh);
    println!("Ctrl+C encerra.");

    if let Err(error) = tokio::signal::ctrl_c().await {
        eprintln!("erro ao aguardar Ctrl+C: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
