//! Importar, exportar, backup e restauração. Os caminhos são escolhidos no
//! diálogo nativo aberto aqui: o WebView não informa caminhos.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt as _;
use ynetconsole_core::{pick, tr};
use ynetconsole_manager::ImportSummary;

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;

/// Mesmo limite do importador; conferido antes de ler tudo para a memória.
const MAX_IMPORT: u64 = 5 * 1024 * 1024;

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Json,
    Csv,
}

fn chosen(path: Option<tauri_plugin_dialog::FilePath>) -> CommandResult<Option<PathBuf>> {
    path.map(|p| {
        p.into_path().map_err(|_| {
            CommandError::invalid(pick("Caminho de arquivo inválido", "Invalid file path"))
        })
    })
    .transpose()
}

fn file_error(error: std::io::Error) -> CommandError {
    CommandError::invalid(tr!("Falha no arquivo: {error}", "File error: {error}"))
}

/// Grava ao lado e só então troca: um erro no meio não destrói o arquivo que já
/// existia no destino.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".tmp-{}", std::process::id()));
    let temporary = PathBuf::from(temporary);
    let written = fs::write(&temporary, bytes).and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// Devolve o caminho gravado, ou `None` se o usuário desistiu.
#[tauri::command]
pub async fn data_export(
    app: AppHandle,
    state: State<'_, AppState>,
    format: ExportFormat,
) -> CommandResult<Option<String>> {
    let manager = state.manager()?;
    let (name, extension) = match format {
        ExportFormat::Json => ("ynetconsole.json", "json"),
        ExportFormat::Csv => (
            pick("ynetconsole-dispositivos.csv", "ynetconsole-devices.csv"),
            "csv",
        ),
    };
    let picked = app
        .dialog()
        .file()
        .set_title(pick("Exportar", "Export"))
        .set_file_name(name)
        .add_filter(extension.to_uppercase(), &[extension])
        .blocking_save_file();
    let Some(path) = chosen(picked)? else {
        return Ok(None);
    };
    let text = match format {
        ExportFormat::Json => manager.export_json().await?,
        ExportFormat::Csv => manager.export_csv().await?,
    };
    write_whole(&path, text.as_bytes()).map_err(file_error)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub async fn data_import(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Option<ImportSummary>> {
    let manager = state.manager()?;
    let picked = app
        .dialog()
        .file()
        .set_title(pick("Importar", "Import"))
        .add_filter(pick("JSON ou CSV", "JSON or CSV"), &["json", "csv"])
        .blocking_pick_file();
    let Some(path) = chosen(picked)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .map_err(file_error)?
        .take(MAX_IMPORT + 1)
        .read_to_end(&mut bytes)
        .map_err(file_error)?;
    if bytes.len() as u64 > MAX_IMPORT {
        return Err(CommandError::invalid(pick(
            "Arquivo maior que 5 MB",
            "File larger than 5 MB",
        )));
    }
    let is_csv = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
    let text = decode(bytes, is_csv)?;
    let summary = if is_csv {
        manager.import_csv(&text).await?
    } else {
        manager.import_json(&text).await?
    };
    Ok(Some(summary))
}

/// O Excel em pt-BR grava CSV em Windows-1252; o JSON é sempre UTF-8.
fn decode(bytes: Vec<u8>, is_csv: bool) -> CommandResult<String> {
    match String::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(error) if is_csv => Ok(encoding_rs::WINDOWS_1252
            .decode_without_bom_handling(error.as_bytes())
            .0
            .into_owned()),
        Err(_) => Err(CommandError::invalid(pick(
            "O arquivo não está em UTF-8",
            "The file is not UTF-8",
        ))),
    }
}

#[tauri::command]
pub async fn data_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Option<String>> {
    let manager = state.manager()?;
    let picked = app
        .dialog()
        .file()
        .set_title(pick("Fazer backup do banco", "Back up the database"))
        .set_file_name("ynetconsole-backup.db")
        .add_filter(
            pick("Banco do Ynetconsole", "Ynetconsole database"),
            &["db"],
        )
        .blocking_save_file();
    let Some(path) = chosen(picked)? else {
        return Ok(None);
    };
    manager.backup_to(&path).await?;
    Ok(Some(path.display().to_string()))
}

/// Prepara a restauração; ela acontece quando o aplicativo abrir de novo.
/// `true` quando há algo para aplicar.
#[tauri::command]
pub async fn data_restore(app: AppHandle, state: State<'_, AppState>) -> CommandResult<bool> {
    let picked = app
        .dialog()
        .file()
        .set_title(pick("Restaurar um backup", "Restore a backup"))
        .add_filter(
            pick("Banco do Ynetconsole", "Ynetconsole database"),
            &["db"],
        )
        .blocking_pick_file();
    let Some(path) = chosen(picked)? else {
        return Ok(false);
    };
    ynetconsole_db::backup::stage_restore(&path, &state.database_path())
        .await
        .map_err(|e| CommandError::invalid(e.to_string()))?;
    Ok(true)
}

/// Desiste de uma restauração que ainda não foi aplicada.
#[tauri::command]
pub fn data_restore_cancel(state: State<'_, AppState>) -> CommandResult<()> {
    ynetconsole_db::backup::cancel_pending(&state.database_path())
        .map_err(|e| CommandError::invalid(e.to_string()))
}

#[tauri::command]
pub fn app_restart(app: AppHandle, state: State<'_, AppState>) {
    state.close_sessions();
    app.restart();
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn csv_from_excel_is_read_and_json_is_not_guessed() {
        let latin = b"name,host\nS\xe3o Paulo,10.0.0.1\n".to_vec();
        assert!(decode(latin.clone(), true).unwrap().contains("São Paulo"));
        assert!(decode(latin, false).is_err());
    }
}
