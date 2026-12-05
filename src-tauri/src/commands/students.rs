use crate::{map_core_err, AppState};
use degrau_core::{CreateStudentInput, Student};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct CreateStudentPayload {
    pub name: String,
    pub birth_year: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStudentPayload {
    pub id: String,
    pub name: String,
    pub birth_year: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct ArchiveStudentPayload {
    pub id: String,
    #[serde(default)]
    pub panel_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SetCurrentStudentPayload {
    pub student_id: String,
}

#[tauri::command]
pub async fn list_students(state: State<'_, AppState>) -> Result<Vec<Student>, String> {
    state.services.list_students().await.map_err(map_core_err)
}

#[tauri::command]
pub async fn create_student(
    state: State<'_, AppState>,
    payload: CreateStudentPayload,
) -> Result<Student, String> {
    state
        .services
        .create_student(&CreateStudentInput {
            name: payload.name,
            birth_year: payload.birth_year,
        })
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn update_student(
    state: State<'_, AppState>,
    payload: UpdateStudentPayload,
) -> Result<Student, String> {
    state
        .services
        .update_student(&payload.id, &payload.name, payload.birth_year)
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn archive_student(
    state: State<'_, AppState>,
    payload: ArchiveStudentPayload,
) -> Result<(), String> {
    state
        .services
        .archive_student_authorized(&payload.id, payload.panel_token.as_deref())
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn get_current_student(state: State<'_, AppState>) -> Result<Option<Student>, String> {
    state
        .services
        .get_current_student()
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn set_current_student(
    state: State<'_, AppState>,
    payload: SetCurrentStudentPayload,
) -> Result<Student, String> {
    state
        .services
        .set_current_student(&payload.student_id)
        .await
        .map_err(map_core_err)
}
