use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::{AppHandle, Manager as _};
use tracing_appender::non_blocking::WorkerGuard;
use ynetconsole_core::{Language, pick, set_language, tr};
use ynetconsole_db::Database;
use ynetconsole_db::backup::{self, BackupError};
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
        // Até o banco abrir, vale o idioma do sistema.
        set_language(Language::Auto, &system_language());

        let mut restored = Ok(false);
        let services = std::fs::create_dir_all(&data_dir)
            .map_err(|e| {
                tr!(
                    "Não foi possível criar a pasta de dados: {e}",
                    "Could not create the data folder: {e}"
                )
            })
            .and_then(|()| {
                tauri::async_runtime::block_on(async {
                    restored = backup::apply_pending_restore(&database_path(&data_dir)).await;
                    let services = open_services(&data_dir).await?;
                    match services.manager.settings().await {
                        Ok(settings) => set_language(settings.language, &system_language()),
                        Err(error) => tracing::warn!(%error, "ajustes não foram lidos"),
                    }
                    Ok(services)
                })
            });
        // Depois do idioma escolhido, para o aviso sair nele.
        let restore_notice = restore_notice(restored);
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

/// Idioma do sistema operacional; vazio se não der para saber.
pub fn system_language() -> String {
    sys_locale::get_locale().unwrap_or_default()
}

/// O que dizer sobre a restauração pendente. Se ela falhou, o banco atual
/// continua lá: melhor abrir com ele, dizendo o que houve, do que não abrir.
fn restore_notice(restored: Result<bool, BackupError>) -> Option<RestoreNotice> {
    match restored {
        Ok(true) => {
            tracing::info!("backup restaurado");
            Some(RestoreNotice {
                failed: false,
                message: pick(
                    "Backup restaurado. O banco anterior foi guardado na pasta de dados",
                    "Backup restored. The previous database was kept in the data folder",
                )
                .into(),
            })
        }
        Ok(false) => None,
        Err(error) => {
            tracing::error!(%error, "a restauração pendente falhou");
            Some(RestoreNotice {
                failed: true,
                message: tr!(
                    "O backup não foi restaurado: {error}",
                    "The backup was not restored: {error}"
                ),
            })
        }
    }
}

async fn open_services(data_dir: &Path) -> Result<Services, String> {
    let path = database_path(data_dir);
    let database = Database::open(&path).await.map_err(|e| {
        tr!(
            "Não foi possível abrir o banco de dados: {e}",
            "Could not open the database: {e}"
        )
    })?;
    let vault = OsVault::new().map_err(|e| e.to_string())?;
    let manager = Arc::new(Manager::new(database, Arc::new(vault)));
    let sessions = Sessions::new(Arc::clone(&manager));
    Ok(Services { manager, sessions })
}
