use crate::{map_core_err, AppState};
use degrau_core::{PlacementStep, Track};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct StartPlacementPayload {
    pub student_id: String,
    pub track: Track,
}

#[derive(Debug, Deserialize)]
pub struct PlacementAnswerPayload {
    pub placement_id: String,
    pub given_answer: String,
}

#[derive(Debug, Deserialize)]
pub struct AbortPlacementPayload {
    pub placement_id: String,
}

#[tauri::command]
pub async fn start_placement(
    state: State<'_, AppState>,
    payload: StartPlacementPayload,
) -> Result<PlacementStep, String> {
    state
        .services
        .start_placement(&payload.student_id, payload.track)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn placement_answer(
    state: State<'_, AppState>,
    payload: PlacementAnswerPayload,
) -> Result<PlacementStep, String> {
    state
        .services
        .placement_answer(&payload.placement_id, &payload.given_answer)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub fn abort_placement(
    state: State<'_, AppState>,
    payload: AbortPlacementPayload,
) -> Result<(), String> {
    state
        .services
        .abort_placement(&payload.placement_id)
        .map_err(map_core_err)
}
