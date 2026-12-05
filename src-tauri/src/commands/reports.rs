use crate::{map_core_err, AppState};
use degrau_core::{
    BlockDetailAttempt, BlockHistoryPage, CommonErrorsReport, DailyActivityDay, PanelStudent,
    StreakSummary, StudentOverviewReport,
};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct PanelTokenPayload {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct StudentRangeReportPayload {
    pub token: String,
    pub student_id: String,
    pub range_days: u32,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Deserialize)]
pub struct StudentStreaksPayload {
    pub token: String,
    pub student_id: String,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Deserialize)]
pub struct BlockHistoryPayload {
    pub token: String,
    pub student_id: String,
    pub limit: u32,
    pub offset: u64,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Deserialize)]
pub struct BlockDetailPayload {
    pub token: String,
    pub block_result_id: String,
}

#[tauri::command]
pub async fn list_panel_students(
    state: State<'_, AppState>,
    payload: PanelTokenPayload,
) -> Result<Vec<PanelStudent>, String> {
    state
        .services
        .list_panel_students(&payload.token)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_student_overview(
    state: State<'_, AppState>,
    payload: StudentRangeReportPayload,
) -> Result<StudentOverviewReport, String> {
    state
        .services
        .get_student_overview(
            &payload.token,
            &payload.student_id,
            payload.range_days,
            payload.tz_offset_minutes,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_daily_activity(
    state: State<'_, AppState>,
    payload: StudentRangeReportPayload,
) -> Result<Vec<DailyActivityDay>, String> {
    state
        .services
        .get_daily_activity(
            &payload.token,
            &payload.student_id,
            payload.range_days,
            payload.tz_offset_minutes,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_streaks(
    state: State<'_, AppState>,
    payload: StudentStreaksPayload,
) -> Result<StreakSummary, String> {
    state
        .services
        .get_streaks(
            &payload.token,
            &payload.student_id,
            payload.tz_offset_minutes,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_common_errors(
    state: State<'_, AppState>,
    payload: StudentRangeReportPayload,
) -> Result<CommonErrorsReport, String> {
    state
        .services
        .get_common_errors(
            &payload.token,
            &payload.student_id,
            payload.range_days,
            payload.tz_offset_minutes,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_block_history(
    state: State<'_, AppState>,
    payload: BlockHistoryPayload,
) -> Result<BlockHistoryPage, String> {
    state
        .services
        .get_block_history(
            &payload.token,
            &payload.student_id,
            payload.limit,
            payload.offset,
            payload.tz_offset_minutes,
        )
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_block_detail(
    state: State<'_, AppState>,
    payload: BlockDetailPayload,
) -> Result<Vec<BlockDetailAttempt>, String> {
    state
        .services
        .get_block_detail(&payload.token, &payload.block_result_id)
        .await
        .map_err(map_core_err)
}
