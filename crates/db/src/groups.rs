use sqlx::SqliteConnection;
use ynetconsole_core::Group;

use crate::Result;

pub async fn list(conn: &mut SqliteConnection) -> Result<Vec<Group>> {
    let rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT id, parent_id, name FROM device_groups ORDER BY name COLLATE NOCASE, id",
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, parent_id, name)| Group {
            id,
            parent_id,
            name,
        })
        .collect())
}

pub async fn insert(conn: &mut SqliteConnection, group: &Group, now: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO device_groups (id, parent_id, name, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)",
    )
    .bind(&group.id)
    .bind(&group.parent_id)
    .bind(&group.name)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn update(conn: &mut SqliteConnection, group: &Group, now: i64) -> Result<()> {
    sqlx::query("UPDATE device_groups SET parent_id = ?, name = ?, updated_at = ? WHERE id = ?")
        .bind(&group.parent_id)
        .bind(&group.name)
        .bind(now)
        .bind(&group.id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn delete(conn: &mut SqliteConnection, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM device_groups WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}
