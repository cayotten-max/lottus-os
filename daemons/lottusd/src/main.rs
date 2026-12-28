//! `lottusd` executable entrypoint — runs the local IPC daemon until `Ctrl+C` or `lottus daemon stop`.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use clap::Parser;
use lottus_core::{OS_CODENAME, OS_NAME};
use lottusd::{DaemonConfig, start_daemon};

/// `LottusOS` system daemon (`lottusd`).
#[derive(Debug, Parser)]
#[command(
    name = "lottusd",
    version,
    about = "Daemon de sistema do LottusOS (Named Pipe no Windows / Unix Socket no Linux)."
)]
struct DaemonCli {
    /// Sobrescreve o endpoint IPC padrão (`\\.\pipe\lottusd` ou `<runtime>/lottusd.sock`).
    #[arg(long)]
    endpoint: Option<String>,

    /// Usa bancos SQLite em memória (`:memory:`) para desenvolvimento isolado ou testes.
    #[arg(long)]
    in_memory_db: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = DaemonCli::parse();
    let config = DaemonConfig::from_cli(args.endpoint.as_deref(), args.in_memory_db);

    let daemon = match start_daemon(&config) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("[lottusd] Falha ao iniciar daemon: {err}");
            return ExitCode::FAILURE;
        }
    };

    println!(
        "[{OS_NAME} {OS_CODENAME}] lottusd v{} ouvindo em {} (in-memory DB: {})",
        env!("CARGO_PKG_VERSION"),
        daemon.endpoint(),
        args.in_memory_db
    );
    println!("[lottusd] Pressione Ctrl+C ou execute `lottus daemon stop` para encerrar.");

    let mut shutdown_rx = daemon.subscribe_shutdown();
    let ctrl_c_shutdown = async {
        if tokio::signal::ctrl_c().await.is_ok() {
            println!("\n[lottusd] Sinal Ctrl+C recebido — iniciando encerramento limpo...");
            daemon.request_shutdown();
        }
    };

    tokio::select! {
        () = ctrl_c_shutdown => {}
        () = async {
            while !*shutdown_rx.borrow() {
                if shutdown_rx.changed().await.is_err() {
                    break;
                }
            }
        } => {}
    }

    match daemon.wait().await {
        Ok(()) => {
            println!("[lottusd] Encerrado com segurança.");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("[lottusd] Erro ao encerrar daemon: {err}");
            ExitCode::FAILURE
        }
    }
}
