//! Persistência em SQLite. Só este crate escreve SQL, sempre com parâmetros
//! vinculados (o `sqlx` 0.9 recusa SQL montado em tempo de execução).

use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::time::Duration;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Sqlite, SqlitePool, Transaction};
use thiserror::Error;
use ynetconsole_core::tr;

pub mod backup;
pub mod credentials;
pub mod devices;
pub mod groups;
pub mod history;
pub mod known_hosts;
pub mod settings;

pub use sqlx::SqliteConnection;

#[derive(Debug, Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("{}", tr!("falha ao atualizar o banco: {e}", "failed to update the database: {e}", e = .0))]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("{}", tr!("valor inválido no banco: {e}", "invalid value in the database: {e}", e = .0))]
    Corrupt(&'static str),
}

impl DbError {
    pub fn is_unique_violation(&self) -> bool {
        matches!(self, Self::Sqlx(sqlx::Error::Database(e)) if e.is_unique_violation())
    }
}

pub type Result<T> = std::result::Result<T, DbError>;

#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Abre (ou cria) o banco e aplica as migrações pendentes.
    pub async fn open(path: &Path) -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await?;
        sqlx::migrate!().run(&pool).await?;
        history::close_orphans(&pool).await?;
        Ok(Self { pool })
    }

    /// Transação de leitura: as consultas enxergam o mesmo instante.
    pub async fn read(&self) -> Result<Tx> {
        Ok(Tx(self.pool.begin().await?))
    }

    /// Transação de escrita; pega o bloqueio já no início.
    pub async fn write(&self) -> Result<Tx> {
        Ok(Tx(self.pool.begin_with("BEGIN IMMEDIATE").await?))
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

/// Transação aberta. Descartada sem `commit`, é desfeita.
pub struct Tx(Transaction<'static, Sqlite>);

impl Tx {
    pub async fn commit(self) -> Result<()> {
        Ok(self.0.commit().await?)
    }
}

impl Deref for Tx {
    type Target = SqliteConnection;

    fn deref(&self) -> &SqliteConnection {
        &self.0
    }
}

impl DerefMut for Tx {
    fn deref_mut(&mut self) -> &mut SqliteConnection {
        &mut self.0
    }
}
