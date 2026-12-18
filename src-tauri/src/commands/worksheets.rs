use crate::{map_core_err, AppState};
use degrau_core::{
    AnswerKey, GradeSubmission, GradedWorksheetResult, PlacementResult, PlacementResultDetail,
    PrintableWorksheet, StageId, Track, WorksheetStatus, WorksheetSummary,
};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct CreateWorksheetsPayload {
    pub student_id: String,
    pub track: Track,
    pub stage_id: Option<StageId>,
    pub count: u32,
}

#[derive(Debug, Deserialize)]
pub struct CreatePlacementWorksheetPayload {
    pub student_id: String,
    pub track: Track,
}

#[derive(Debug, Deserialize)]
pub struct ListWorksheetsPayload {
    pub student_id: String,
    pub status: Option<WorksheetStatus>,
}

#[derive(Debug, Deserialize)]
pub struct WorksheetIdPayload {
    pub worksheet_id: String,
}

#[derive(Debug, Deserialize)]
pub struct GradeWorksheetPayload {
    pub student_id: String,
    pub worksheet_id: String,
    pub submission: GradeSubmission,
    pub total_seconds: u32,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Deserialize)]
pub struct GradePlacementWorksheetPayload {
    pub student_id: String,
    pub worksheet_id: String,
    pub submission: GradeSubmission,
    #[serde(default)]
    pub total_seconds: Option<u32>,
}

#[tauri::command]
pub async fn create_worksheets(
    state: State<'_, AppState>,
    payload: CreateWorksheetsPayload,
) -> Result<Vec<WorksheetSummary>, String> {
    state
        .services
        .create_worksheets(
            &payload.student_id,
            payload.track,
            payload.stage_id,
            payload.count,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn create_placement_worksheet(
    state: State<'_, AppState>,
    payload: CreatePlacementWorksheetPayload,
) -> Result<WorksheetSummary, String> {
    state
        .services
        .create_placement_worksheet(&payload.student_id, payload.track)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn list_worksheets(
    state: State<'_, AppState>,
    payload: ListWorksheetsPayload,
) -> Result<Vec<WorksheetSummary>, String> {
    state
        .services
        .list_worksheets(&payload.student_id, payload.status)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_worksheet_for_print(
    state: State<'_, AppState>,
    payload: WorksheetIdPayload,
) -> Result<PrintableWorksheet, String> {
    state
        .services
        .get_worksheet_for_print(&payload.worksheet_id)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_answer_key(
    state: State<'_, AppState>,
    payload: WorksheetIdPayload,
) -> Result<AnswerKey, String> {
    state
        .services
        .get_answer_key(&payload.worksheet_id)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn mark_worksheet_printed(
    state: State<'_, AppState>,
    payload: WorksheetIdPayload,
) -> Result<WorksheetSummary, String> {
    state
        .services
        .mark_worksheet_printed(&payload.worksheet_id)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn grade_worksheet(
    state: State<'_, AppState>,
    payload: GradeWorksheetPayload,
) -> Result<GradedWorksheetResult, String> {
    state
        .services
        .grade_worksheet(
            &payload.student_id,
            &payload.worksheet_id,
            &payload.submission,
            payload.total_seconds,
            payload.tz_offset_minutes,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn grade_placement_worksheet(
    state: State<'_, AppState>,
    payload: GradePlacementWorksheetPayload,
) -> Result<PlacementResult, String> {
    state
        .services
        .grade_placement_worksheet_with_time(
            &payload.student_id,
            &payload.worksheet_id,
            &payload.submission,
            payload.total_seconds,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_placement_result(
    state: State<'_, AppState>,
    payload: WorksheetIdPayload,
) -> Result<PlacementResultDetail, String> {
    state
        .services
        .get_placement_result(&payload.worksheet_id)
        .await
        .map_err(map_core_err)
}
