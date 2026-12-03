use crate::{map_core_err, AppState};
use degrau_core::{CreateStudentInput, Student};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
pub struct CreateStudentPayload {
    pub name: String,
    pub birth_year: Option<i32>,
}

/// Comandos mínimos provisórios da Fase 3 (cadastro completo e nivelamento entram na Fase 4).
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
