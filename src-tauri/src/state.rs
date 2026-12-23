use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::{AppHandle, Manager as _};
use tracing_appender::non_blocking::WorkerGuard;
use ynetconsole_db::{Database, backup};
use ynetconsole_manager::Manager;
use ynetconsole_session::Sessions;
use ynetconsole_vault::OsVault;

use crate::error::CommandError;
use crate::logging;

struct Services {
    manager: Arc<Manager>,
    sessions: Sessions,
}

#[derive(Clone, serde::Serialize)]
pub struct RestoreNotice {
    pub failed: bool,
    pub message: String,
}

pub struct AppState {
    /// `Err` quando o banco ou o cofre não abriram; a interface mostra o motivo.
    services: Result<Services, String>,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    /// O que aconteceu com uma restauração pendente nesta abertura.
    pub restore_notice: Option<RestoreNotice>,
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

        let mut restore_notice = None;
        let services = std::fs::create_dir_all(&data_dir)
            .map_err(|e| format!("Não foi possível criar a pasta de dados: {e}"))
            .and_then(|()| {
                tauri::async_runtime::block_on(async {
                    restore_notice = apply_restore(&database_path(&data_dir)).await;
                    open_services(&data_dir).await
                })
            });
        if let Err(error) = &services {
            tracing::error!(%error, "falha na inicialização");
        }
        Ok(Self {
            services,
            data_dir,
            log_dir,
            restore_notice,
            _log_guard: log_guard,
        })
    }

    fn services(&self) -> Result<&Services, CommandError> {
        self.services
            .as_ref()
            .map_err(|message| CommandError::startup(message))
    }

    pub fn manager(&self) -> Result<&Manager, CommandError> {
        Ok(&self.services()?.manager)
    }

    pub fn sessions(&self) -> Result<&Sessions, CommandError> {
        Ok(&self.services()?.sessions)
    }

    pub fn open_sessions(&self) -> usize {
        self.services.as_ref().map_or(0, |s| s.sessions.count())
    }

    pub fn close_sessions(&self) {
        if let Ok(services) = &self.services {
            services.sessions.close_all();
        }
    }

    pub fn database_path(&self) -> PathBuf {
        database_path(&self.data_dir)
    }

    pub fn startup_error(&self) -> Option<&str> {
        self.services.as_ref().err().map(String::as_str)
    }
}

fn database_path(data_dir: &Path) -> PathBuf {
    data_dir.join("ynetconsole.db")
}

/// Aplica a restauração pendente. Se falhar, o banco atual continua lá: melhor
/// abrir com ele, dizendo o que houve, do que não abrir.
async fn apply_restore(path: &Path) -> Option<RestoreNotice> {
    match backup::apply_pending_restore(path).await {
        Ok(true) => {
            tracing::info!("backup restaurado");
            Some(RestoreNotice {
                failed: false,
                message: "Backup restaurado. O banco anterior foi guardado na pasta de dados"
                    .into(),
            })
        }
        Ok(false) => None,
        Err(error) => {
            tracing::error!(%error, "a restauração pendente falhou");
            Some(RestoreNotice {
                failed: true,
                message: format!("O backup não foi restaurado: {error}"),
            })
        }
    }
}

async fn open_services(data_dir: &Path) -> Result<Services, String> {
    let path = database_path(data_dir);
    let database = Database::open(&path)
        .await
        .map_err(|e| format!("Não foi possível abrir o banco de dados: {e}"))?;
    let vault = OsVault::new().map_err(|e| e.to_string())?;
    let manager = Arc::new(Manager::new(database, Arc::new(vault)));
    let sessions = Sessions::new(Arc::clone(&manager));
    Ok(Services { manager, sessions })
}
