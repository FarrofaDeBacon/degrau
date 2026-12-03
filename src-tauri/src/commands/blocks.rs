use crate::{map_core_err, AppState};
use degrau_core::{
    StartedBlock, StudentProgressOverview, SubmittedAnswerInput, SubmittedBlock, Track,
};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct GetProgressPayload {
    pub student_id: String,
}

#[derive(Debug, Deserialize)]
pub struct StartBlockPayload {
    pub student_id: String,
    pub track: Track,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Deserialize)]
pub struct SubmitBlockPayload {
    pub block_id: String,
    pub answers: Vec<SubmittedAnswerInput>,
}

#[tauri::command]
pub async fn get_progress(
    state: State<'_, AppState>,
    payload: GetProgressPayload,
) -> Result<StudentProgressOverview, String> {
    state
        .services
        .get_progress(&payload.student_id)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn start_block(
    state: State<'_, AppState>,
    payload: StartBlockPayload,
) -> Result<StartedBlock, String> {
    state
        .services
        .start_block(
            &payload.student_id,
            payload.track,
            payload.tz_offset_minutes,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn submit_block(
    state: State<'_, AppState>,
    payload: SubmitBlockPayload,
) -> Result<SubmittedBlock, String> {
    state
        .services
        .submit_block(&payload.block_id, &payload.answers)
        .await
        .map_err(map_core_err)
}
