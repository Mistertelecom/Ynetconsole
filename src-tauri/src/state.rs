use std::path::PathBuf;
use std::sync::Arc;

use tauri::{AppHandle, Manager as _};
use tracing_appender::non_blocking::WorkerGuard;
use ynetconsole_db::Database;
use ynetconsole_manager::Manager;
use ynetconsole_vault::OsVault;

use crate::error::CommandError;
use crate::logging;

pub struct AppState {
    /// `Err` quando o banco ou o cofre não abriram; a interface mostra o motivo.
    manager: Result<Manager, String>,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    _log_guard: Option<WorkerGuard>,
}

impl AppState {
    pub fn start(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        // A variável permite um perfil separado (testes ou uso portátil).
        let data_dir = match std::env::var_os("YNETCONSOLE_DATA_DIR") {
            Some(dir) if !dir.is_empty() => PathBuf::from(dir),
            _ => app.path().app_data_dir()?,
        };
        let log_dir = data_dir.join("logs");
        let log_guard = logging::init(&log_dir);
        tracing::info!(version = env!("CARGO_PKG_VERSION"), "iniciando");

        let manager = std::fs::create_dir_all(&data_dir)
            .map_err(|e| format!("Não foi possível criar a pasta de dados: {e}"))
            .and_then(|()| tauri::async_runtime::block_on(open_manager(&data_dir)));
        if let Err(error) = &manager {
            tracing::error!(%error, "falha na inicialização");
        }
        Ok(Self {
            manager,
            data_dir,
            log_dir,
            _log_guard: log_guard,
        })
    }

    pub fn manager(&self) -> Result<&Manager, CommandError> {
        self.manager
            .as_ref()
            .map_err(|message| CommandError::startup(message))
    }

    pub fn startup_error(&self) -> Option<&str> {
        self.manager.as_ref().err().map(String::as_str)
    }
}

async fn open_manager(data_dir: &std::path::Path) -> Result<Manager, String> {
    let database = Database::open(&data_dir.join("ynetconsole.db"))
        .await
        .map_err(|e| format!("Não foi possível abrir o banco de dados: {e}"))?;
    let vault = OsVault::new().map_err(|e| e.to_string())?;
    Ok(Manager::new(database, Arc::new(vault)))
}
