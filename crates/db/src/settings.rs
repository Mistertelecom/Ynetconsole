//! Tabela chave/valor das preferências.

use sqlx::SqliteConnection;

use crate::Result;

pub async fn get(conn: &mut SqliteConnection, key: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT value FROM application_settings WHERE key = ?")
            .bind(key)
            .fetch_optional(conn)
            .await?,
    )
}

pub async fn put(conn: &mut SqliteConnection, key: &str, value: &str, now: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO application_settings (key, value, updated_at) VALUES (?, ?, ?)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(value)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}
