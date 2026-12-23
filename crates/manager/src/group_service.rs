use std::collections::HashSet;

use ynetconsole_core::{CoreError, Group, MAX_GROUP_DEPTH, pick, tr, validate_group_name};
use ynetconsole_db::{devices, groups};

use crate::{Manager, Result, new_id, now_ms};

fn find<'a>(all: &'a [Group], id: &str) -> Result<&'a Group> {
    Ok(all
        .iter()
        .find(|g| g.id == id)
        .ok_or(CoreError::NotFound("Grupo"))?)
}

/// Nível de um grupo: 1 para os da raiz.
fn depth(all: &[Group], id: Option<&str>) -> usize {
    let mut current = id;
    let mut level = 0;
    while let Some(id) = current {
        level += 1;
        if level > all.len() {
            break;
        }
        current = all
            .iter()
            .find(|g| g.id == id)
            .and_then(|g| g.parent_id.as_deref());
    }
    level
}

/// Quantos níveis a subárvore de `id` ocupa, contando ele.
fn height(all: &[Group], id: &str) -> usize {
    1 + all
        .iter()
        .filter(|g| g.parent_id.as_deref() == Some(id))
        .map(|g| height(all, &g.id))
        .max()
        .unwrap_or(0)
}

fn too_deep() -> CoreError {
    CoreError::Conflict(tr!(
        "A árvore aceita no máximo {MAX_GROUP_DEPTH} níveis de grupos",
        "The tree accepts at most {MAX_GROUP_DEPTH} levels of groups"
    ))
}

impl Manager {
    pub async fn create_group(&self, name: &str, parent_id: Option<String>) -> Result<Group> {
        let name = validate_group_name(name)?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let all = groups::list(&mut tx).await?;
        if let Some(parent) = &parent_id {
            find(&all, parent)?;
        }
        if depth(&all, parent_id.as_deref()) >= MAX_GROUP_DEPTH {
            return Err(too_deep().into());
        }
        let group = Group {
            id: new_id(),
            parent_id,
            name,
        };
        groups::insert(&mut tx, &group, now_ms()).await?;
        tx.commit().await?;
        Ok(group)
    }

    pub async fn rename_group(&self, id: &str, name: &str) -> Result<()> {
        let name = validate_group_name(name)?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let all = groups::list(&mut tx).await?;
        let mut group = find(&all, id)?.clone();
        group.name = name;
        groups::update(&mut tx, &group, now_ms()).await?;
        Ok(tx.commit().await?)
    }

    pub async fn move_group(&self, id: &str, parent_id: Option<String>) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let all = groups::list(&mut tx).await?;
        let mut group = find(&all, id)?.clone();

        // Sobe a partir do destino: passar pelo próprio grupo seria um ciclo.
        let mut ancestor = parent_id.as_deref();
        for _ in 0..=all.len() {
            let Some(current) = ancestor else { break };
            if current == id {
                return Err(CoreError::Conflict(
                    pick(
                        "Um grupo não pode ficar dentro dele mesmo",
                        "A group cannot be placed inside itself",
                    )
                    .into(),
                )
                .into());
            }
            ancestor = find(&all, current)?.parent_id.as_deref();
        }
        if depth(&all, parent_id.as_deref()) + height(&all, id) > MAX_GROUP_DEPTH {
            return Err(too_deep().into());
        }
        group.parent_id = parent_id;
        groups::update(&mut tx, &group, now_ms()).await?;
        Ok(tx.commit().await?)
    }

    /// Não apaga equipamentos: subgrupos e dispositivos sobem um nível.
    pub async fn delete_group(&self, id: &str) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let all = groups::list(&mut tx).await?;
        let group = find(&all, id)?.clone();
        let now = now_ms();

        devices::reassign_group(&mut tx, id, group.parent_id.as_deref(), now).await?;

        // O grupo que sai libera o próprio nome para um filho homônimo.
        let mut leaving = group.clone();
        leaving.name = group.id.clone();
        groups::update(&mut tx, &leaving, now).await?;

        // Como o índice do SQLite, a comparação ignora caixa só em ASCII.
        let mut taken: HashSet<String> = all
            .iter()
            .filter(|g| g.parent_id == group.parent_id && g.id != id)
            .map(|g| g.name.to_ascii_lowercase())
            .collect();
        for child in all.iter().filter(|g| g.parent_id.as_deref() == Some(id)) {
            let mut moved = child.clone();
            moved.parent_id = group.parent_id.clone();
            let mut n = 2;
            while taken.contains(&moved.name.to_ascii_lowercase()) {
                let suffix = format!(" ({n})");
                moved.name = child.name.chars().take(64 - suffix.len()).collect();
                moved.name.push_str(&suffix);
                n += 1;
            }
            taken.insert(moved.name.to_ascii_lowercase());
            groups::update(&mut tx, &moved, now).await?;
        }
        groups::delete(&mut tx, id).await?;
        Ok(tx.commit().await?)
    }
}
