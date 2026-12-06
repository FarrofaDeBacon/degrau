pub mod commands;
pub mod contracts;
pub mod seed;

use degrau_core::{CoreError, CoreServices};
use degrau_store_sqlite::{apply_pending_restore, init_db, DbPool, SqliteStore};
use seed::SystemSeedSource;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

static LOG_GUARD: OnceLock<WorkerGuard> = OnceLock::new();

pub struct AppState {
    pub services: CoreServices,
    pub db_pool: DbPool,
    pub app_version: String,
    pub db_path: PathBuf,
    pub log_dir: PathBuf,
}

pub fn map_core_err(err: CoreError) -> String {
    match &err {
        CoreError::TransientConflict(_) => {
            "O banco local está ocupado no momento. Tente novamente em instantes.".to_string()
        }
        _ => err.to_string(),
    }
}

fn init_logging(log_dir: &Path) {
    let file_appender = tracing_appender::rolling::daily(log_dir, "degrau.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let _ = LOG_GUARD.set(guard);

    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(non_blocking);

    let stdout_layer = if cfg!(debug_assertions) {
        Some(tracing_subscriber::fmt::layer())
    } else {
        None
    };

    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(file_layer)
        .with(stdout_layer)
        .try_init();
}

/// Resolve o caminho do banco SQLite local.
/// O gancho `DEGRAU_FORCE_DB_PATH` existe apenas em debug para testes de inicialização.
pub fn resolve_db_path(app_dir: &Path) -> PathBuf {
    #[cfg(debug_assertions)]
    if let Ok(forced_path) = std::env::var("DEGRAU_FORCE_DB_PATH") {
        let trimmed = forced_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    app_dir.join("degrau.db")
}

async fn initialize_app(app_handle: &AppHandle) -> Result<AppState, (String, String)> {
    let app_dir = app_handle.path().app_data_dir().map_err(|e| {
        (
            format!("Falha ao localizar diretório de dados do aplicativo: {e}"),
            String::from("indisponível"),
        )
    })?;

    let log_dir = app_dir.join("logs");
    let log_dir_display = log_dir.display().to_string();

    std::fs::create_dir_all(&app_dir).map_err(|e| {
        (
            format!(
                "Falha ao criar diretório de dados do aplicativo ({}): {e}",
                app_dir.display()
            ),
            log_dir_display.clone(),
        )
    })?;

    std::fs::create_dir_all(&log_dir).map_err(|e| {
        (
            format!(
                "Falha ao criar diretório de logs ({}): {e}",
                log_dir.display()
            ),
            log_dir_display.clone(),
        )
    })?;

    init_logging(&log_dir);

    let db_path = resolve_db_path(&app_dir);
    tracing::info!("Verificando restauração pendente antes de abrir o banco SQLite");

    let restore_outcome = apply_pending_restore(&db_path).await.map_err(|e| {
        tracing::error!("Erro ao aplicar restauração pendente no boot: {}", e);
        (
            format!("Falha ao aplicar restauração pendente do banco de dados: {e}"),
            log_dir_display.clone(),
        )
    })?;

    tracing::info!("Inicializando banco SQLite local");

    let pool = init_db(&db_path).await.map_err(|e| {
        tracing::error!("Erro crítico ao inicializar banco SQLite: {}", e);
        (
            format!("Falha ao inicializar ou migrar o banco de dados local: {e}"),
            log_dir_display.clone(),
        )
    })?;

    let store_bundle = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
    let services = CoreServices::with_seed_source(store_bundle, Arc::new(SystemSeedSource::new()));

    if let Err(err) = services.record_boot_restore_outcome(&restore_outcome).await {
        tracing::warn!(
            error = %err,
            "Não foi possível registrar o aviso pós-restauração em setting"
        );
    }

    let app_version = env!("CARGO_PKG_VERSION").to_string();

    tracing::info!(version = %app_version, "Degrau inicializado com sucesso");

    Ok(AppState {
        services,
        db_pool: pool,
        app_version,
        db_path,
        log_dir,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_handle = app.handle().clone();

            tauri::async_runtime::block_on(async move {
                match initialize_app(&app_handle).await {
                    Ok(state) => {
                        app_handle.manage(state);
                        Ok(())
                    }
                    Err((err_msg, log_path_display)) => {
                        tracing::error!("Inicialização abortada: {}", err_msg);

                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.hide();
                        }

                        let exit_handle = app_handle.clone();
                        app_handle
                            .dialog()
                            .message(format!(
                                "Não foi possível iniciar o Degrau.\n\nMotivo: {err_msg}\n\nPasta de logs: {log_path_display}"
                            ))
                            .title("Degrau — Erro de Inicialização")
                            .kind(MessageDialogKind::Error)
                            .buttons(MessageDialogButtons::Ok)
                            .show(move |_| {
                                exit_handle.exit(1);
                            });

                        Ok(())
                    }
                }
            })
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::get_app_status,
            commands::system::get_setting,
            commands::system::set_setting,
            commands::students::list_students,
            commands::students::create_student,
            commands::students::update_student,
            commands::students::archive_student,
            commands::students::get_current_student,
            commands::students::set_current_student,
            commands::blocks::get_progress,
            commands::blocks::start_block,
            commands::blocks::submit_block,
            commands::placement::start_placement,
            commands::placement::placement_answer,
            commands::placement::abort_placement,
            commands::daily::get_daily_plan,
            commands::daily::set_daily_block_count,
            commands::worksheets::create_worksheets,
            commands::worksheets::create_placement_worksheet,
            commands::worksheets::list_worksheets,
            commands::worksheets::get_worksheet_for_print,
            commands::worksheets::get_answer_key,
            commands::worksheets::mark_worksheet_printed,
            commands::worksheets::grade_worksheet,
            commands::worksheets::grade_placement_worksheet,
            commands::backup::export_backup,
            commands::backup::pick_backup_to_restore,
            commands::backup::restore_backup,
            commands::backup::get_backup_status,
            commands::backup::get_storage_info,
            commands::backup::get_support_info,
            commands::backup::ack_restore_notice,
            commands::panel::get_panel_status,
            commands::panel::setup_parent_pin,
            commands::panel::unlock_parent_panel,
            commands::panel::lock_parent_panel,
            commands::panel::change_parent_pin,
            commands::panel::reset_parent_pin,
            commands::panel::get_student_pace,
            commands::panel::set_student_pace,
            commands::panel::set_track_unlocked,
            commands::catalog::list_track_catalog,
            commands::catalog::get_track_status,
            commands::catalog::mark_stage_intro_seen,
            commands::reports::list_panel_students,
            commands::reports::get_student_overview,
            commands::reports::get_daily_activity,
            commands::reports::get_streaks,
            commands::reports::get_common_errors,
            commands::reports::get_block_history,
            commands::reports::get_block_detail,
        ])
        .build(tauri::generate_context!());

    match app_result {
        Ok(app) => {
            app.run(|_app_handle, _event| {});
        }
        Err(e) => {
            tracing::error!("Aplicação Tauri encerrada com erro: {}", e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_db_path_uses_degrau_db_inside_app_dir() {
        let dir = PathBuf::from("degrau-data");
        let resolved = resolve_db_path(&dir);
        assert_eq!(resolved, dir.join("degrau.db"));
    }

    #[test]
    fn map_core_err_hides_transient_details() {
        let msg = map_core_err(CoreError::TransientConflict("SQLITE_BUSY".to_string()));
        assert!(!msg.contains("SQLITE_BUSY"));
    }
}
