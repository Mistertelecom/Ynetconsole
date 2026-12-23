//! Backup e restauração do arquivo do banco.
//!
//! O backup é um `VACUUM INTO`: uma cópia consistente, mesmo com o banco em uso.
//! A restauração acontece em duas etapas porque o banco aberto não pode ser
//! trocado por baixo do aplicativo: `stage_restore` valida e deixa o arquivo ao
//! lado do banco, e `apply_pending_restore` o coloca no lugar na próxima
//! abertura, antes de `Database::open`.
//!
//! As operações de arquivo são curtas e síncronas (`std::fs`): o banco de um
//! gerenciador de dispositivos tem poucos megabytes.

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};
use thiserror::Error;
use ynetconsole_core::{pick, tr};

use crate::{Database, DbError};

const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";

/// Tabelas da primeira migração: sem elas o arquivo não é um banco do aplicativo.
const REQUIRED_TABLES: [&str; 9] = [
    "device_groups",
    "credentials",
    "devices",
    "device_tags",
    "favorites",
    "connection_history",
    "command_history",
    "application_settings",
    "_sqlx_migrations",
];

#[derive(Debug, Error)]
pub enum BackupError {
    /// Problema com o arquivo escolhido; a mensagem pode ser mostrada ao usuário.
    #[error("{0}")]
    Invalid(String),
    #[error("{}", tr!("falha ao acessar o arquivo: {e}", "failed to access the file: {e}", e = .0))]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Db(#[from] DbError),
}

impl From<sqlx::Error> for BackupError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error.into())
    }
}

pub type Result<T> = std::result::Result<T, BackupError>;

fn invalid(message: &str) -> BackupError {
    BackupError::Invalid(message.to_owned())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn unique_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(".tmp-{}-{nanos}", std::process::id())
}

/// Onde a restauração escolhida espera pela próxima abertura: `<banco>.restore`.
pub fn pending_path(database: &Path) -> PathBuf {
    with_suffix(database, ".restore")
}

/// Caminho com os links resolvidos; o arquivo ainda pode não existir.
fn resolved(path: &Path) -> PathBuf {
    if let Ok(real) = fs::canonicalize(path) {
        return real;
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    match (fs::canonicalize(parent), path.file_name()) {
        (Ok(dir), Some(name)) => dir.join(name),
        _ => path.to_path_buf(),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    resolved(a) == resolved(b)
}

fn remove_if_exists(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn remove_sidecars(path: &Path) -> std::io::Result<()> {
    remove_if_exists(&with_suffix(path, "-wal"))?;
    remove_if_exists(&with_suffix(path, "-shm"))
}

/// Cópia consistente do banco em uso para `destination`. Um arquivo que já
/// exista é substituído só no fim, com a cópia nova já completa.
pub async fn backup_to(db: &Database, destination: &Path) -> Result<()> {
    let files: Vec<(i64, String, String)> = sqlx::query_as("PRAGMA database_list")
        .fetch_all(&db.pool)
        .await?;
    if let Some((_, _, current)) = files.iter().find(|(_, name, _)| name == "main")
        && !current.is_empty()
    {
        let current = Path::new(current);
        let protected = [
            current.to_path_buf(),
            with_suffix(current, "-wal"),
            with_suffix(current, "-shm"),
        ];
        if protected.iter().any(|p| same_file(p, destination)) {
            return Err(invalid(pick(
                "O destino não pode ser o próprio banco em uso: escolha outro arquivo",
                "The destination cannot be the database in use: choose another file",
            )));
        }
    }
    if destination.is_dir() {
        return Err(invalid(pick(
            "O destino é uma pasta: informe o nome do arquivo",
            "The destination is a folder: enter a file name",
        )));
    }
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(invalid(pick(
            "A pasta de destino não existe",
            "The destination folder does not exist",
        )));
    }

    let temporary = with_suffix(destination, &unique_suffix());
    let written = vacuum_into(&db.pool, &temporary).await;
    let outcome = match written {
        Ok(()) => fs::rename(&temporary, destination).map_err(BackupError::from),
        Err(e) => Err(e),
    };
    if outcome.is_err() {
        let _ = remove_if_exists(&temporary);
    }
    outcome
}

async fn vacuum_into<'e, E>(executor: E, target: &Path) -> Result<()>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let target = target.to_str().ok_or_else(|| {
        invalid(pick(
            "O caminho do arquivo tem caracteres inválidos",
            "The file path has invalid characters",
        ))
    })?;
    sqlx::query("VACUUM INTO ?")
        .bind(target)
        .execute(executor)
        .await?;
    Ok(())
}

/// Abre o arquivo somente leitura e confere que é um banco íntegro do
/// aplicativo, numa versão que esta compilação entende.
async fn open_checked(path: &Path) -> Result<SqliteConnection> {
    let not_a_backup = || {
        invalid(pick(
            "O arquivo escolhido não é um backup do Ynetconsole",
            "The chosen file is not a Ynetconsole backup",
        ))
    };

    let meta = fs::metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => invalid(pick(
            "O arquivo escolhido não existe",
            "The chosen file does not exist",
        )),
        _ => BackupError::Io(e),
    })?;
    if !meta.is_file() {
        return Err(invalid(pick(
            "Escolha um arquivo, não uma pasta",
            "Choose a file, not a folder",
        )));
    }
    let mut header = [0_u8; 16];
    let mut file = fs::File::open(path)?;
    if file.read_exact(&mut header).is_err() || &header != SQLITE_HEADER {
        return Err(not_a_backup());
    }
    drop(file);

    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .create_if_missing(false);
    let mut conn = SqliteConnection::connect_with(&options)
        .await
        .map_err(|_| not_a_backup())?;
    match check_contents(&mut conn).await {
        Ok(()) => Ok(conn),
        Err(e) => {
            let _ = conn.close().await;
            Err(e)
        }
    }
}

async fn check_contents(conn: &mut SqliteConnection) -> Result<()> {
    let corrupt = || {
        invalid(pick(
            "O arquivo escolhido está corrompido e não pode ser restaurado",
            "The chosen file is corrupted and cannot be restored",
        ))
    };
    let verdict: Vec<String> = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_all(&mut *conn)
        .await
        .map_err(|_| corrupt())?;
    if verdict != ["ok"] {
        return Err(corrupt());
    }

    let tables: Vec<String> =
        sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type = 'table'")
            .fetch_all(&mut *conn)
            .await
            .map_err(|_| corrupt())?;
    let tables: HashSet<String> = tables.into_iter().collect();
    if REQUIRED_TABLES.iter().any(|t| !tables.contains(*t)) {
        return Err(invalid(pick(
            "O arquivo escolhido não é um backup do Ynetconsole: faltam tabelas do aplicativo",
            "The chosen file is not a Ynetconsole backup: application tables are missing",
        )));
    }

    // Gatilho ou visão o aplicativo não cria: um arquivo que traz um foi alterado.
    let extras: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type IN ('trigger', 'view')")
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| corrupt())?;
    if extras > 0 {
        return Err(invalid(pick(
            "O arquivo tem objetos que o Ynetconsole não cria e não será restaurado",
            "The file has objects that Ynetconsole does not create and will not be restored",
        )));
    }

    let applied: Vec<(i64, Vec<u8>, bool)> =
        sqlx::query_as("SELECT version, checksum, success FROM _sqlx_migrations")
            .fetch_all(&mut *conn)
            .await
            .map_err(|_| corrupt())?;
    if applied.is_empty() {
        return Err(invalid(pick(
            "O backup não tem o histórico de atualizações do banco",
            "The backup has no database update history",
        )));
    }
    let known = sqlx::migrate!();
    let supported = known
        .migrations
        .iter()
        .map(|m| m.version)
        .max()
        .unwrap_or(0);
    for (version, checksum, success) in applied {
        if !success {
            return Err(invalid(pick(
                "O backup foi feito no meio de uma atualização do banco e não pode ser restaurado",
                "The backup was made in the middle of a database update and cannot be restored",
            )));
        }
        if version > supported {
            return Err(invalid(pick(
                "Este backup foi feito por uma versão mais nova do Ynetconsole: atualize o aplicativo antes de restaurar",
                "This backup was made by a newer version of Ynetconsole: update the app before restoring",
            )));
        }
        // A mesma conferência que `Database::open` faria depois da troca.
        let matches = known
            .migrations
            .iter()
            .any(|m| m.version == version && m.checksum.as_ref() == checksum.as_slice());
        if !matches {
            return Err(invalid(pick(
                "O backup vem de uma versão incompatível do Ynetconsole e não pode ser restaurado",
                "The backup comes from an incompatible version of Ynetconsole and cannot be restored",
            )));
        }
    }
    Ok(())
}

/// Há uma restauração esperando a próxima abertura?
pub fn has_pending(database: &Path) -> bool {
    pending_path(database).exists()
}

/// Desiste da restauração pendente; o banco atual fica como está.
pub fn cancel_pending(database: &Path) -> Result<()> {
    let pending = pending_path(database);
    remove_if_exists(&pending)?;
    remove_sidecars(&pending)?;
    Ok(())
}

/// Ao reiniciar, o processo anterior pode levar um instante para soltar o banco.
async fn rename_retrying(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempt = 0;
    loop {
        match fs::rename(from, to) {
            Err(e) if attempt < 20 && e.kind() != std::io::ErrorKind::NotFound => {
                attempt += 1;
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            done => return done,
        }
    }
}

/// Valida `source` e o deixa em `pending_path(database)`, sem tocar no banco
/// em uso. Só `apply_pending_restore` faz a troca.
pub async fn stage_restore(source: &Path, database: &Path) -> Result<()> {
    if same_file(source, database) {
        return Err(invalid(pick(
            "Escolha um arquivo de backup, não o banco em uso",
            "Choose a backup file, not the database in use",
        )));
    }
    let mut conn = open_checked(source).await?;

    let pending = pending_path(database);
    let temporary = with_suffix(&pending, &unique_suffix());
    // VACUUM INTO em vez de copiar o arquivo: leva junto o que ainda estiver no -wal.
    let written = vacuum_into(&mut conn, &temporary).await;
    let _ = conn.close().await;
    let outcome = match written {
        Ok(()) => remove_sidecars(&pending)
            .and_then(|()| fs::rename(&temporary, &pending))
            .map_err(BackupError::from),
        Err(e) => Err(e),
    };
    if outcome.is_err() {
        let _ = remove_if_exists(&temporary);
    }
    outcome
}

/// Chamado antes de `Database::open`. Havendo uma restauração pendente, guarda o
/// banco atual como `<banco>.antes-da-restauracao-<hora>` e coloca o pendente no lugar.
/// Devolve `true` quando trocou. Em qualquer falha o banco atual continua onde
/// estava; um pendente inválido é descartado para não travar toda abertura.
pub async fn apply_pending_restore(database: &Path) -> Result<bool> {
    let pending = pending_path(database);
    if !pending.try_exists()? {
        return Ok(false);
    }
    match open_checked(&pending).await {
        Ok(conn) => {
            let _ = conn.close().await;
        }
        Err(e @ BackupError::Invalid(_)) => {
            let _ = remove_if_exists(&pending);
            let _ = remove_sidecars(&pending);
            return Err(e);
        }
        Err(e) => return Err(e),
    }
    // Abrir somente leitura pode ter deixado arquivos auxiliares ao lado.
    remove_sidecars(&pending)?;

    let had_database = database.try_exists()?;
    // Cada restauração guarda a sua cópia: a anterior não é apagada.
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut saved = with_suffix(database, &format!(".antes-da-restauracao-{stamp}"));
    let mut n = 1;
    while saved.try_exists()? {
        n += 1;
        saved = with_suffix(database, &format!(".antes-da-restauracao-{stamp}-{n}"));
    }
    if had_database {
        checkpoint(database).await;
        rename_retrying(database, &saved).await?;
    }
    let undo = |error: std::io::Error| {
        if had_database {
            let _ = fs::rename(&saved, database);
        }
        BackupError::Io(error)
    };
    // Auxiliares do banco antigo não podem acompanhar o arquivo novo.
    remove_sidecars(database).map_err(undo)?;
    rename_retrying(&pending, database).await.map_err(undo)?;
    Ok(true)
}

/// Passa o conteúdo do -wal para o arquivo principal antes de guardá-lo.
/// Se não der, segue: o banco antigo é só a cópia de segurança.
async fn checkpoint(database: &Path) {
    let options = SqliteConnectOptions::new()
        .filename(database)
        .create_if_missing(false);
    if let Ok(mut conn) = SqliteConnection::connect_with(&options).await {
        let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&mut conn)
            .await;
        let _ = conn.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_sits_next_to_the_database() {
        assert_eq!(
            pending_path(Path::new("dados/app.db")),
            PathBuf::from("dados/app.db.restore")
        );
    }
}
