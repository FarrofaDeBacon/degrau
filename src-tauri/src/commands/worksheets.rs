use crate::{map_core_err, AppState};
use degrau_core::{
    AnswerKey, GradeSubmission, GradedWorksheetResult, PaperPlan, PlacementResult,
    PlacementResultDetail, PrepareTodaySheetsResult, PrintableWorksheet, StageId, Track,
    WorksheetStatus, WorksheetSummary,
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

#[derive(Debug, Deserialize)]
pub struct GetPaperPlanPayload {
    pub student_id: String,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Deserialize)]
pub struct PrepareTodaySheetsPayload {
    pub student_id: String,
    pub track: Track,
    pub tz_offset_minutes: i32,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub force_new: bool,
}

#[derive(Debug, Deserialize)]
pub struct SetTrackSheetsPerDayPayload {
    pub token: String,
    pub student_id: String,
    pub track: Track,
    pub sheets: Option<u32>,
}

#[tauri::command]
pub async fn get_paper_plan(
    state: State<'_, AppState>,
    payload: GetPaperPlanPayload,
) -> Result<PaperPlan, String> {
    state
        .services
        .get_paper_plan(&payload.student_id, payload.tz_offset_minutes)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn prepare_today_sheets(
    state: State<'_, AppState>,
    payload: PrepareTodaySheetsPayload,
) -> Result<PrepareTodaySheetsResult, String> {
    state
        .services
        .prepare_today_sheets(
            &payload.student_id,
            payload.track,
            payload.tz_offset_minutes,
            payload.count,
            payload.force_new,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn set_track_sheets_per_day(
    state: State<'_, AppState>,
    payload: SetTrackSheetsPerDayPayload,
) -> Result<Option<u32>, String> {
    state
        .services
        .set_track_sheets_per_day(
            &payload.token,
            &payload.student_id,
            payload.track,
            payload.sheets,
        )
        .await
        .map_err(map_core_err)
}
