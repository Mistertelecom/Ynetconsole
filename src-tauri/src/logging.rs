use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;

/// Log diário com 7 dias de retenção. Sem arquivo, o app segue funcionando.
pub fn init(log_dir: &Path) -> Option<WorkerGuard> {
    // A limpeza dos logs antigos lê a pasta antes de o appender criá-la.
    if let Err(error) = std::fs::create_dir_all(log_dir) {
        eprintln!("sem arquivo de log: {error}");
        return None;
    }
    let appender = match RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("ynetconsole")
        .filename_suffix("log")
        .max_log_files(7)
        .build(log_dir)
    {
        Ok(appender) => appender,
        Err(error) => {
            eprintln!("sem arquivo de log: {error}");
            return None;
        }
    };
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let installed = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .try_init()
        .is_ok();
    if installed {
        std::panic::set_hook(Box::new(|info| tracing::error!("panic: {info}")));
    }
    installed.then_some(guard)
}
