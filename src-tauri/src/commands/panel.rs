use crate::{map_core_err, AppState};
use degrau_core::{
    PanelStatus, PanelUnlockResult, PinResetResult, PinSetupResult, Track, TrackStatusItem,
};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct SetupParentPinPayload {
    pub pin: String,
    pub pin_confirm: String,
}

#[derive(Debug, Deserialize)]
pub struct UnlockParentPanelPayload {
    pub pin: String,
}

#[derive(Debug, Deserialize)]
pub struct LockParentPanelPayload {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangeParentPinPayload {
    pub token: String,
    pub current_pin: String,
    pub new_pin: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetParentPinPayload {
    pub recovery_code: String,
    pub new_pin: String,
}

#[derive(Debug, Deserialize)]
pub struct GetStudentPacePayload {
    pub token: String,
    pub student_id: String,
}

#[derive(Debug, Deserialize)]
pub struct SetStudentPacePayload {
    pub token: String,
    pub student_id: String,
    pub percent: u32,
}

#[derive(Debug, Deserialize)]
pub struct SetTrackUnlockedPayload {
    pub token: String,
    pub student_id: String,
    pub track: Track,
    pub unlocked: bool,
}

#[tauri::command]
pub async fn get_panel_status(state: State<'_, AppState>) -> Result<PanelStatus, String> {
    state
        .services
        .get_panel_status()
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn setup_parent_pin(
    state: State<'_, AppState>,
    payload: SetupParentPinPayload,
) -> Result<PinSetupResult, String> {
    state
        .services
        .setup_parent_pin(&payload.pin, &payload.pin_confirm)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn unlock_parent_panel(
    state: State<'_, AppState>,
    payload: UnlockParentPanelPayload,
) -> Result<PanelUnlockResult, String> {
    state
        .services
        .unlock_parent_panel(&payload.pin)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn lock_parent_panel(
    state: State<'_, AppState>,
    payload: LockParentPanelPayload,
) -> Result<(), String> {
    state
        .services
        .lock_parent_panel(&payload.token)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn change_parent_pin(
    state: State<'_, AppState>,
    payload: ChangeParentPinPayload,
) -> Result<PinSetupResult, String> {
    state
        .services
        .change_parent_pin(&payload.token, &payload.current_pin, &payload.new_pin)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn reset_parent_pin(
    state: State<'_, AppState>,
    payload: ResetParentPinPayload,
) -> Result<PinResetResult, String> {
    state
        .services
        .reset_parent_pin(&payload.recovery_code, &payload.new_pin)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_student_pace(
    state: State<'_, AppState>,
    payload: GetStudentPacePayload,
) -> Result<u32, String> {
    state
        .services
        .get_student_pace(&payload.token, &payload.student_id)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn set_student_pace(
    state: State<'_, AppState>,
    payload: SetStudentPacePayload,
) -> Result<u32, String> {
    state
        .services
        .set_student_pace(&payload.token, &payload.student_id, payload.percent)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn set_track_unlocked(
    state: State<'_, AppState>,
    payload: SetTrackUnlockedPayload,
) -> Result<TrackStatusItem, String> {
    state
        .services
        .set_track_unlocked(
            &payload.token,
            &payload.student_id,
            payload.track,
            payload.unlocked,
        )
        .await
        .map_err(map_core_err)
}
