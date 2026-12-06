use crate::{map_core_err, AppState};
use chrono::Local;
use degrau_core::{
    BackupCandidate, BackupResult, BackupStatus, RestoreStaged, StorageInfo, SupportInfo,
};
use serde::Deserialize;
use std::time::Duration;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Default, Deserialize)]
pub struct PickBackupToRestorePayload {
    #[serde(default)]
    pub panel_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RestoreBackupPayload {
    pub token: String,
    #[serde(default)]
    pub panel_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GetBackupStatusPayload {
    pub tz_offset_minutes: i32,
}

fn default_backup_filename() -> String {
    Local::now()
        .format("degrau-backup-%Y%m%d-%H%M%S.db")
        .to_string()
}

#[tauri::command]
pub async fn export_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<BackupResult>, String> {
    let default_name = default_backup_filename();
    let (tx, rx) = tokio::sync::oneshot::channel();

    app.dialog()
        .file()
        .set_title("Salvar backup do Degrau")
        .set_file_name(&default_name)
        .add_filter("Banco de dados do Degrau", &["db"])
        .save_file(move |file_path| {
            let _ = tx.send(file_path);
        });

    let chosen = rx
        .await
        .map_err(|_| "Não foi possível abrir o diálogo de salvamento.".to_string())?;

    let Some(file_path) = chosen else {
        return Ok(None);
    };

    let dest = file_path
        .into_path()
        .map_err(|_| "O local escolhido não é um caminho de arquivo válido.".to_string())?;

    state
        .services
        .export_backup_to(&dest)
        .await
        .map(Some)
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn pick_backup_to_restore(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: Option<PickBackupToRestorePayload>,
) -> Result<Option<BackupCandidate>, String> {
    let panel_token = payload.and_then(|p| p.panel_token);
    state
        .services
        .require_parent_session_if_pin_configured(panel_token.as_deref())
        .await
        .map_err(map_core_err)?;

    let (tx, rx) = tokio::sync::oneshot::channel();

    app.dialog()
        .file()
        .set_title("Escolher arquivo de backup do Degrau")
        .add_filter("Banco de dados do Degrau", &["db"])
        .pick_file(move |file_path| {
            let _ = tx.send(file_path);
        });

    let chosen = rx
        .await
        .map_err(|_| "Não foi possível abrir o seletor de arquivos.".to_string())?;

    let Some(file_path) = chosen else {
        return Ok(None);
    };

    let source = file_path
        .into_path()
        .map_err(|_| "O arquivo escolhido não possui caminho local válido.".to_string())?;

    state
        .services
        .register_restore_candidate_authorized(source, panel_token.as_deref())
        .await
        .map(Some)
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn restore_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: RestoreBackupPayload,
) -> Result<RestoreStaged, String> {
    let staged = state
        .services
        .stage_restore_from_token_authorized(&payload.token, payload.panel_token.as_deref())
        .await
        .map_err(map_core_err)?;

    let exit_handle = app.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(450)).await;
        exit_handle.exit(0);
    });

    Ok(staged)
}

#[tauri::command]
pub async fn get_backup_status(
    state: State<'_, AppState>,
    payload: GetBackupStatusPayload,
) -> Result<BackupStatus, String> {
    state
        .services
        .get_backup_status(payload.tz_offset_minutes)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_storage_info(state: State<'_, AppState>) -> Result<StorageInfo, String> {
    state
        .services
        .get_storage_info_with_channel(
            &state.db_path,
            &state.log_dir,
            &state.app_version,
            state.build_channel,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn ack_restore_notice(state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .ack_restore_notice()
        .await
        .map_err(map_core_err)
}

fn detect_os_info() -> String {
    let os_name = match std::env::consts::OS {
        "windows" => "Windows",
        "linux" => "Linux",
        "macos" => "macOS",
        other => other,
    };
    format!("{os_name} ({})", std::env::consts::ARCH)
}

#[tauri::command]
pub async fn get_support_info(state: State<'_, AppState>) -> Result<SupportInfo, String> {
    let os_info = detect_os_info();
    let webview_version = tauri::webview_version().ok();
    state
        .services
        .get_support_info(
            &state.app_version,
            &os_info,
            webview_version.as_deref(),
            &state.log_dir,
        )
        .await
        .map_err(map_core_err)
}
