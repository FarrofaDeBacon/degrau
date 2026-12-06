use crate::{map_core_err, AppState};
use degrau_core::{StageId, TrackInfo, TrackStatusItem};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct GetTrackStatusPayload {
    pub student_id: String,
}

#[derive(Debug, Deserialize)]
pub struct MarkStageIntroSeenPayload {
    pub student_id: String,
    pub stage_id: StageId,
}

#[tauri::command]
pub async fn list_track_catalog(state: State<'_, AppState>) -> Result<Vec<TrackInfo>, String> {
    Ok(state.services.list_track_catalog())
}

#[tauri::command]
pub async fn get_track_status(
    state: State<'_, AppState>,
    payload: GetTrackStatusPayload,
) -> Result<Vec<TrackStatusItem>, String> {
    state
        .services
        .get_track_status(&payload.student_id)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn mark_stage_intro_seen(
    state: State<'_, AppState>,
    payload: MarkStageIntroSeenPayload,
) -> Result<(), String> {
    state
        .services
        .mark_stage_intro_seen(&payload.student_id, &payload.stage_id)
        .await
        .map_err(map_core_err)
}
