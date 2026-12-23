use sqlx::{FromRow, SqliteConnection};

use crate::Result;

/// Chave de servidor que o usuário aceitou.
#[derive(Debug, Clone, PartialEq, Eq, FromRow, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownHost {
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    /// Chave no formato OpenSSH (`ssh-ed25519 AAAA...`).
    pub public_key: String,
    pub fingerprint: String,
    pub created_at: i64,
}

pub async fn get(conn: &mut SqliteConnection, host: &str, port: u16) -> Result<Option<KnownHost>> {
    Ok(
        sqlx::query_as("SELECT * FROM known_hosts WHERE host = ? AND port = ?")
            .bind(host)
            .bind(port)
            .fetch_optional(conn)
            .await?,
    )
}

pub async fn list(conn: &mut SqliteConnection) -> Result<Vec<KnownHost>> {
    Ok(
        sqlx::query_as("SELECT * FROM known_hosts ORDER BY host, port")
            .fetch_all(conn)
            .await?,
    )
}

pub async fn put(conn: &mut SqliteConnection, entry: &KnownHost) -> Result<()> {
    sqlx::query(
        "INSERT OR REPLACE INTO known_hosts
            (host, port, algorithm, public_key, fingerprint, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&entry.host)
    .bind(entry.port)
    .bind(&entry.algorithm)
    .bind(&entry.public_key)
    .bind(&entry.fingerprint)
    .bind(entry.created_at)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn delete(conn: &mut SqliteConnection, host: &str, port: u16) -> Result<bool> {
    let result = sqlx::query("DELETE FROM known_hosts WHERE host = ? AND port = ?")
        .bind(host)
        .bind(port)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}
