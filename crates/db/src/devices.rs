use std::collections::HashMap;

use sqlx::{FromRow, SqliteConnection};
use ynetconsole_core::{AuthMethod, Device, DeviceInput, HostKeyPolicy, Protocol};

use crate::{DbError, Result};

#[derive(FromRow)]
struct DeviceRow {
    id: String,
    group_id: Option<String>,
    credential_id: Option<String>,
    name: String,
    host: String,
    port: u16,
    protocol: String,
    username: String,
    auth_method: String,
    private_key_path: Option<String>,
    has_secret: bool,
    description: String,
    vendor: String,
    model: String,
    color: Option<String>,
    connect_timeout_secs: u32,
    keepalive_secs: u32,
    host_key_policy: String,
    terminal_type: String,
    charset: String,
    legacy_ssh: bool,
    jump_device_id: Option<String>,
    favorite: bool,
    created_at: i64,
    updated_at: i64,
}

impl DeviceRow {
    fn into_device(self, tags: Vec<String>) -> Result<Device> {
        Ok(Device {
            id: self.id,
            group_id: self.group_id,
            credential_id: self.credential_id,
            name: self.name,
            host: self.host,
            port: self.port,
            protocol: Protocol::parse(&self.protocol).ok_or(DbError::Corrupt("protocol"))?,
            username: self.username,
            auth_method: AuthMethod::parse(&self.auth_method)
                .ok_or(DbError::Corrupt("auth_method"))?,
            private_key_path: self.private_key_path,
            has_secret: self.has_secret,
            description: self.description,
            vendor: self.vendor,
            model: self.model,
            tags,
            color: self.color,
            connect_timeout_secs: self.connect_timeout_secs,
            keepalive_secs: self.keepalive_secs,
            host_key_policy: HostKeyPolicy::parse(&self.host_key_policy)
                .ok_or(DbError::Corrupt("host_key_policy"))?,
            terminal_type: self.terminal_type,
            charset: self.charset,
            legacy_ssh: self.legacy_ssh,
            jump_device_id: self.jump_device_id,
            favorite: self.favorite,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

pub async fn list(conn: &mut SqliteConnection) -> Result<Vec<Device>> {
    let rows: Vec<DeviceRow> = sqlx::query_as(
        "SELECT d.*, f.device_id IS NOT NULL AS favorite
         FROM devices d LEFT JOIN favorites f ON f.device_id = d.id
         ORDER BY d.name COLLATE NOCASE, d.id",
    )
    .fetch_all(&mut *conn)
    .await?;

    let tag_rows: Vec<(String, String)> =
        sqlx::query_as("SELECT device_id, tag FROM device_tags ORDER BY device_id, position")
            .fetch_all(&mut *conn)
            .await?;
    let mut tags: HashMap<String, Vec<String>> = HashMap::new();
    for (device_id, tag) in tag_rows {
        tags.entry(device_id).or_default().push(tag);
    }

    rows.into_iter()
        .map(|row| {
            let own = tags.remove(&row.id).unwrap_or_default();
            row.into_device(own)
        })
        .collect()
}

pub async fn get(conn: &mut SqliteConnection, id: &str) -> Result<Option<Device>> {
    let row: Option<DeviceRow> = sqlx::query_as(
        "SELECT d.*, f.device_id IS NOT NULL AS favorite
         FROM devices d LEFT JOIN favorites f ON f.device_id = d.id
         WHERE d.id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else { return Ok(None) };
    let tags: Vec<String> =
        sqlx::query_scalar("SELECT tag FROM device_tags WHERE device_id = ? ORDER BY position")
            .bind(id)
            .fetch_all(&mut *conn)
            .await?;
    row.into_device(tags).map(Some)
}

/// `input` precisa ter passado por `DeviceInput::validated`.
pub async fn insert(
    conn: &mut SqliteConnection,
    id: &str,
    input: &DeviceInput,
    has_secret: bool,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO devices (
            id, group_id, credential_id, name, host, port, protocol, username, auth_method,
            private_key_path, has_secret, description, vendor, model, color,
            connect_timeout_secs, keepalive_secs, host_key_policy, terminal_type, charset,
            created_at, updated_at, legacy_ssh, jump_device_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
            ?18, ?19, ?20, ?21, ?21, ?22, ?23)",
    )
    .bind(id)
    .bind(&input.group_id)
    .bind(&input.credential_id)
    .bind(&input.name)
    .bind(&input.host)
    .bind(input.port)
    .bind(input.protocol.as_str())
    .bind(&input.username)
    .bind(input.auth_method.as_str())
    .bind(&input.private_key_path)
    .bind(has_secret)
    .bind(&input.description)
    .bind(&input.vendor)
    .bind(&input.model)
    .bind(&input.color)
    .bind(input.connect_timeout_secs)
    .bind(input.keepalive_secs)
    .bind(input.host_key_policy.as_str())
    .bind(&input.terminal_type)
    .bind(&input.charset)
    .bind(now)
    .bind(input.legacy_ssh)
    .bind(&input.jump_device_id)
    .execute(&mut *conn)
    .await?;
    replace_tags(conn, id, &input.tags).await
}

pub async fn update(
    conn: &mut SqliteConnection,
    id: &str,
    input: &DeviceInput,
    has_secret: bool,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE devices SET
            group_id = ?2, credential_id = ?3, name = ?4, host = ?5, port = ?6, protocol = ?7,
            username = ?8, auth_method = ?9, private_key_path = ?10, has_secret = ?11,
            description = ?12, vendor = ?13, model = ?14, color = ?15,
            connect_timeout_secs = ?16, keepalive_secs = ?17, host_key_policy = ?18,
            terminal_type = ?19, charset = ?20, updated_at = ?21, legacy_ssh = ?22,
            jump_device_id = ?23
         WHERE id = ?1",
    )
    .bind(id)
    .bind(&input.group_id)
    .bind(&input.credential_id)
    .bind(&input.name)
    .bind(&input.host)
    .bind(input.port)
    .bind(input.protocol.as_str())
    .bind(&input.username)
    .bind(input.auth_method.as_str())
    .bind(&input.private_key_path)
    .bind(has_secret)
    .bind(&input.description)
    .bind(&input.vendor)
    .bind(&input.model)
    .bind(&input.color)
    .bind(input.connect_timeout_secs)
    .bind(input.keepalive_secs)
    .bind(input.host_key_policy.as_str())
    .bind(&input.terminal_type)
    .bind(&input.charset)
    .bind(now)
    .bind(input.legacy_ssh)
    .bind(&input.jump_device_id)
    .execute(&mut *conn)
    .await?;
    replace_tags(conn, id, &input.tags).await
}

async fn replace_tags(conn: &mut SqliteConnection, id: &str, tags: &[String]) -> Result<()> {
    sqlx::query("DELETE FROM device_tags WHERE device_id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    for (position, tag) in (0_i64..).zip(tags) {
        // OR IGNORE: o NOCASE do SQLite só cobre ASCII; o núcleo já removeu repetidas.
        sqlx::query(
            "INSERT OR IGNORE INTO device_tags (device_id, tag, position) VALUES (?, ?, ?)",
        )
        .bind(id)
        .bind(tag)
        .bind(position)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn delete(conn: &mut SqliteConnection, id: &str) -> Result<bool> {
    let result = sqlx::query("DELETE FROM devices WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Nomes dos dispositivos que usam `id` como salto SSH.
pub async fn behind(conn: &mut SqliteConnection, id: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT name FROM devices WHERE jump_device_id = ? ORDER BY name COLLATE NOCASE",
    )
    .bind(id)
    .fetch_all(conn)
    .await?)
}

pub async fn set_jump(
    conn: &mut SqliteConnection,
    id: &str,
    jump_device_id: Option<&str>,
    now: i64,
) -> Result<()> {
    sqlx::query("UPDATE devices SET jump_device_id = ?, updated_at = ? WHERE id = ?")
        .bind(jump_device_id)
        .bind(now)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn set_group(
    conn: &mut SqliteConnection,
    id: &str,
    group_id: Option<&str>,
    now: i64,
) -> Result<bool> {
    let result = sqlx::query("UPDATE devices SET group_id = ?, updated_at = ? WHERE id = ?")
        .bind(group_id)
        .bind(now)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn reassign_group(
    conn: &mut SqliteConnection,
    from: &str,
    to: Option<&str>,
    now: i64,
) -> Result<()> {
    sqlx::query("UPDATE devices SET group_id = ?, updated_at = ? WHERE group_id = ?")
        .bind(to)
        .bind(now)
        .bind(from)
        .execute(conn)
        .await?;
    Ok(())
}

/// Mantém a coluna igual à da credencial salva que o dispositivo usa.
pub async fn sync_auth_method(
    conn: &mut SqliteConnection,
    credential_id: &str,
    method: AuthMethod,
    now: i64,
) -> Result<()> {
    sqlx::query("UPDATE devices SET auth_method = ?, updated_at = ? WHERE credential_id = ?")
        .bind(method.as_str())
        .bind(now)
        .bind(credential_id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn set_favorite(
    conn: &mut SqliteConnection,
    id: &str,
    favorite: bool,
    now: i64,
) -> Result<()> {
    let query = if favorite {
        sqlx::query("INSERT OR IGNORE INTO favorites (device_id, created_at) VALUES (?, ?)")
            .bind(id)
            .bind(now)
    } else {
        sqlx::query("DELETE FROM favorites WHERE device_id = ?").bind(id)
    };
    query.execute(conn).await?;
    Ok(())
}
