use sqlx::{FromRow, SqliteConnection};
use ynetconsole_core::{AuthMethod, Credential, CredentialInput};

use crate::{DbError, Result};

#[derive(FromRow)]
struct CredentialRow {
    id: String,
    name: String,
    username: String,
    auth_method: String,
    private_key_path: Option<String>,
    has_secret: bool,
    device_count: u32,
}

impl TryFrom<CredentialRow> for Credential {
    type Error = DbError;

    fn try_from(row: CredentialRow) -> Result<Self> {
        Ok(Credential {
            id: row.id,
            name: row.name,
            username: row.username,
            auth_method: AuthMethod::parse(&row.auth_method)
                .ok_or(DbError::Corrupt("auth_method"))?,
            private_key_path: row.private_key_path,
            has_secret: row.has_secret,
            device_count: row.device_count,
        })
    }
}

pub async fn list(conn: &mut SqliteConnection) -> Result<Vec<Credential>> {
    let rows: Vec<CredentialRow> = sqlx::query_as(
        "SELECT c.id, c.name, c.username, c.auth_method, c.private_key_path, c.has_secret,
                (SELECT count(*) FROM devices d WHERE d.credential_id = c.id) AS device_count
         FROM credentials c ORDER BY c.name COLLATE NOCASE, c.id",
    )
    .fetch_all(conn)
    .await?;
    rows.into_iter().map(Credential::try_from).collect()
}

pub async fn get(conn: &mut SqliteConnection, id: &str) -> Result<Option<Credential>> {
    let row: Option<CredentialRow> = sqlx::query_as(
        "SELECT c.id, c.name, c.username, c.auth_method, c.private_key_path, c.has_secret,
                (SELECT count(*) FROM devices d WHERE d.credential_id = c.id) AS device_count
         FROM credentials c WHERE c.id = ?",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?;
    row.map(Credential::try_from).transpose()
}

pub async fn insert(
    conn: &mut SqliteConnection,
    id: &str,
    input: &CredentialInput,
    has_secret: bool,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO credentials
            (id, name, username, auth_method, private_key_path, has_secret, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
    )
    .bind(id)
    .bind(&input.name)
    .bind(&input.username)
    .bind(input.auth_method.as_str())
    .bind(&input.private_key_path)
    .bind(has_secret)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn update(
    conn: &mut SqliteConnection,
    id: &str,
    input: &CredentialInput,
    has_secret: bool,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE credentials SET name = ?, username = ?, auth_method = ?, private_key_path = ?,
            has_secret = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&input.name)
    .bind(&input.username)
    .bind(input.auth_method.as_str())
    .bind(&input.private_key_path)
    .bind(has_secret)
    .bind(now)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn delete(conn: &mut SqliteConnection, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM credentials WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}
