use crate::{map_core_err, AppState};
use degrau_core::{AppStatus, Setting};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct GetSettingPayload {
    pub key: String,
}

#[derive(Debug, Deserialize)]
pub struct SetSettingPayload {
    pub key: String,
    pub value: String,
}

#[tauri::command]
pub async fn get_app_status(state: State<'_, AppState>) -> Result<AppStatus, String> {
    state
        .services
        .get_app_status(&state.app_version)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_setting(
    state: State<'_, AppState>,
    payload: GetSettingPayload,
) -> Result<Option<Setting>, String> {
    state
        .services
        .get_setting(&payload.key)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn set_setting(
    state: State<'_, AppState>,
    payload: SetSettingPayload,
) -> Result<Setting, String> {
    state
        .services
        .set_setting(&payload.key, &payload.value)
        .await
        .map_err(map_core_err)
}
