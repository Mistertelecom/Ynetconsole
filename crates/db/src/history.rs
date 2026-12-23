use sqlx::{FromRow, SqliteConnection};

use crate::Result;

/// Entradas mais antigas que isto são apagadas ao registrar uma nova.
const KEEP: i64 = 2000;

#[derive(Debug, Clone, PartialEq, Eq, FromRow, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub device_id: Option<String>,
    pub device_name: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
    pub started_at: i64,
    pub connected_at: Option<i64>,
    pub ended_at: Option<i64>,
    /// `closed`, `dropped`, `auth_failed` ou `failed`; vazio enquanto aberta.
    pub outcome: Option<String>,
    pub error_message: Option<String>,
}

pub struct NewEntry<'a> {
    pub device_id: &'a str,
    pub device_name: &'a str,
    pub host: &'a str,
    pub port: u16,
    pub protocol: &'a str,
    pub started_at: i64,
}

pub async fn start(conn: &mut SqliteConnection, entry: &NewEntry<'_>) -> Result<i64> {
    let id = sqlx::query(
        "INSERT INTO connection_history (device_id, device_name, host, port, protocol, started_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(entry.device_id)
    .bind(entry.device_name)
    .bind(entry.host)
    .bind(entry.port)
    .bind(entry.protocol)
    .bind(entry.started_at)
    .execute(&mut *conn)
    .await?
    .last_insert_rowid();
    sqlx::query("DELETE FROM connection_history WHERE id <= ?")
        .bind(id - KEEP)
        .execute(conn)
        .await?;
    Ok(id)
}

pub async fn connected(conn: &mut SqliteConnection, id: i64, at: i64) -> Result<()> {
    sqlx::query("UPDATE connection_history SET connected_at = ? WHERE id = ?")
        .bind(at)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn finish(
    conn: &mut SqliteConnection,
    id: i64,
    at: i64,
    outcome: &str,
    error: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "UPDATE connection_history SET ended_at = ?, outcome = ?, error_message = ? WHERE id = ?",
    )
    .bind(at)
    .bind(outcome)
    .bind(error)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Fecha as entradas que ficaram abertas porque o aplicativo saiu sem encerrá-las.
pub(crate) async fn close_orphans<'e, E>(executor: E) -> Result<()>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query(
        "UPDATE connection_history
         SET ended_at = COALESCE(connected_at, started_at), outcome = 'closed'
         WHERE ended_at IS NULL",
    )
    .execute(executor)
    .await?;
    Ok(())
}

pub async fn list(conn: &mut SqliteConnection, limit: u32) -> Result<Vec<HistoryEntry>> {
    Ok(
        sqlx::query_as("SELECT * FROM connection_history ORDER BY id DESC LIMIT ?")
            .bind(limit)
            .fetch_all(conn)
            .await?,
    )
}

pub async fn clear(conn: &mut SqliteConnection) -> Result<()> {
    sqlx::query("DELETE FROM connection_history")
        .execute(conn)
        .await?;
    Ok(())
}
