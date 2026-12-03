use crate::{map_core_err, AppState};
use degrau_core::DailyPlan;
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct GetDailyPlanPayload {
    pub student_id: String,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Deserialize)]
pub struct SetDailyBlockCountPayload {
    pub count: u32,
}

#[tauri::command]
pub async fn get_daily_plan(
    state: State<'_, AppState>,
    payload: GetDailyPlanPayload,
) -> Result<DailyPlan, String> {
    state
        .services
        .get_daily_plan(&payload.student_id, payload.tz_offset_minutes)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn set_daily_block_count(
    state: State<'_, AppState>,
    payload: SetDailyBlockCountPayload,
) -> Result<u32, String> {
    state
        .services
        .set_daily_block_count(payload.count)
        .await
        .map_err(map_core_err)
}
