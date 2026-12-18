pub mod commands;
pub mod contracts;
pub mod seed;

use degrau_core::{CoreError, CoreServices};
use degrau_store_sqlite::{apply_pending_restore, close_db_pool, init_db, DbPool, SqliteStore};
use seed::SystemSeedSource;
use std::path::{Component, Path, PathBuf};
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
    pub build_channel: &'static str,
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

pub const ENV_DEGRAU_DATA_DIR: &str = "DEGRAU_DATA_DIR";
pub const BUILD_CHANNEL_RAW: Option<&str> = option_env!("DEGRAU_CHANNEL");

/// Retorna `true` SOMENTE para builds de release compilados com `DEGRAU_CHANNEL=prod`.
/// Qualquer outro caso (ausente, vazio, "dev", "PROD", ou qualquer build debug) é canal de teste.
pub fn is_prod_channel(channel_env: Option<&str>, is_debug: bool) -> bool {
    !is_debug && matches!(channel_env, Some("prod"))
}

/// Nome canônico do canal de build exposto em `StorageInfo.channel` (`"prod"` ou `"test"`).
pub fn build_channel_name(channel_env: Option<&str>, is_debug: bool) -> &'static str {
    if is_prod_channel(channel_env, is_debug) {
        "prod"
    } else {
        "test"
    }
}

/// Título da janela principal de acordo com o canal de build.
/// Builds fora de produção recebem o sufixo `" (teste)"`.
pub fn window_title_for_channel(channel_env: Option<&str>, is_debug: bool) -> &'static str {
    if is_prod_channel(channel_env, is_debug) {
        "Degrau"
    } else {
        "Degrau (teste)"
    }
}

fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        if let Some(stripped) = raw.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path.to_path_buf()
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let cleaned = strip_windows_verbatim_prefix(path);
    let mut normalized = PathBuf::new();
    for comp in cleaned.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Prefix(p) => normalized.push(p.as_os_str()),
            Component::RootDir => normalized.push(comp.as_os_str()),
            Component::Normal(part) => normalized.push(part),
        }
    }
    normalized
}

fn normalized_components_for_compare(path: &Path) -> Vec<String> {
    let norm = normalize_lexical(path);
    norm.components()
        .map(|c| {
            let text = c.as_os_str().to_string_lossy().to_string();
            if cfg!(windows) {
                text.to_lowercase()
            } else {
                text
            }
        })
        .collect()
}

fn is_same_or_inside_dir(candidate: &Path, forbidden_dir: &Path) -> bool {
    let cand_parts = normalized_components_for_compare(candidate);
    let forb_parts = normalized_components_for_compare(forbidden_dir);
    if !forb_parts.is_empty()
        && cand_parts.len() >= forb_parts.len()
        && cand_parts[..forb_parts.len()] == forb_parts[..]
    {
        return true;
    }

    if let (Ok(canon_cand), Ok(canon_forb)) = (
        std::fs::canonicalize(candidate),
        std::fs::canonicalize(forbidden_dir),
    ) {
        let cc = normalized_components_for_compare(&canon_cand);
        let cf = normalized_components_for_compare(&canon_forb);
        if !cf.is_empty() && cc.len() >= cf.len() && cc[..cf.len()] == cf[..] {
            return true;
        }
    }

    false
}

/// Deriva o diretório padrão isolado de desenvolvimento (`<parent>/<name>.dev`) a partir do diretório real.
pub fn dev_default_data_dir(real_app_dir: &Path) -> PathBuf {
    if let (Some(parent), Some(name)) = (real_app_dir.parent(), real_app_dir.file_name()) {
        return parent.join(format!("{}.dev", name.to_string_lossy()));
    }
    real_app_dir.with_extension("dev")
}

/// Resolve e valida o diretório de dados/logs do aplicativo (ADR-0010).
///
/// Regras em ordem estrita:
/// - Quando `env_override` (`DEGRAU_DATA_DIR`) está presente (em qualquer canal ou perfil):
///   exige caminho não vazio, absoluto, diferente (e fora) de `real_app_dir`, e que não seja um arquivo existente.
/// - Sem `env_override`:
///   - **SOMENTE** `is_debug == false` e `channel_env == Some("prod")` usa `real_app_dir`.
///   - Qualquer outro caso (variável ausente, vazia, `"dev"`, `"test"`, `"PROD"`, ou build `debug`)
///     usa o diretório isolado `<parent>/com.degrau.desktop.dev` (nunca o real).
pub fn resolve_app_data_dir(
    real_app_dir: &Path,
    env_override: Option<&str>,
    is_debug: bool,
    channel_env: Option<&str>,
) -> Result<PathBuf, String> {
    if let Some(raw) = env_override {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(format!(
                "A variável de ambiente {ENV_DEGRAU_DATA_DIR} está vazia. Informe um caminho absoluto isolado."
            ));
        }

        let candidate = PathBuf::from(trimmed);
        if !candidate.is_absolute() {
            return Err(format!(
                "A variável de ambiente {ENV_DEGRAU_DATA_DIR} deve ser um caminho absoluto: '{trimmed}'."
            ));
        }

        if is_same_or_inside_dir(&candidate, real_app_dir) {
            return Err(format!(
                "A variável de ambiente {ENV_DEGRAU_DATA_DIR} não pode apontar para o diretório de dados real do aplicativo instalado."
            ));
        }

        if candidate.exists() && !candidate.is_dir() {
            return Err(format!(
                "A variável de ambiente {ENV_DEGRAU_DATA_DIR} aponta para um arquivo existente e não para um diretório: '{}'.",
                candidate.display()
            ));
        }

        return Ok(candidate);
    }

    if is_prod_channel(channel_env, is_debug) {
        Ok(real_app_dir.to_path_buf())
    } else {
        Ok(dev_default_data_dir(real_app_dir))
    }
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
    let real_app_dir = app_handle.path().app_data_dir().map_err(|e| {
        (
            format!("Falha ao localizar diretório de dados do aplicativo: {e}"),
            String::from("indisponível"),
        )
    })?;

    let env_override = std::env::var(ENV_DEGRAU_DATA_DIR).ok();
    let app_dir = resolve_app_data_dir(
        &real_app_dir,
        env_override.as_deref(),
        cfg!(debug_assertions),
        BUILD_CHANNEL_RAW,
    )
    .map_err(|msg| (msg, String::from("indisponível")))?;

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
    let build_channel = build_channel_name(BUILD_CHANNEL_RAW, cfg!(debug_assertions));

    tracing::info!(
        version = %app_version,
        channel = %build_channel,
        "Degrau inicializado com sucesso"
    );

    Ok(AppState {
        services,
        db_pool: pool,
        app_version,
        build_channel,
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
            if let Some(window) = app_handle.get_webview_window("main") {
                let _ = window.set_title(window_title_for_channel(
                    BUILD_CHANNEL_RAW,
                    cfg!(debug_assertions),
                ));
            }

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
            commands::worksheets::get_placement_result,
            commands::worksheets::get_paper_plan,
            commands::worksheets::prepare_today_sheets,
            commands::worksheets::set_track_sheets_per_day,
            commands::pdf::get_pdf_export_folder,
            commands::pdf::choose_pdf_export_folder,
            commands::pdf::export_worksheet_pdfs,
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
            app.run(|app_handle, event| {
                if let tauri::RunEvent::Exit = event {
                    if let Some(state) = app_handle.try_state::<AppState>() {
                        tauri::async_runtime::block_on(close_db_pool(&state.db_pool));
                    }
                }
            });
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

    #[test]
    fn build_channel_and_window_title_follow_strict_prod_rule() {
        // Somente release + DEGRAU_CHANNEL="prod" exato é produção
        assert!(is_prod_channel(Some("prod"), false));
        assert_eq!(build_channel_name(Some("prod"), false), "prod");
        assert_eq!(window_title_for_channel(Some("prod"), false), "Degrau");

        // Debug nunca é produção, mesmo se DEGRAU_CHANNEL="prod"
        assert!(!is_prod_channel(Some("prod"), true));
        assert_eq!(build_channel_name(Some("prod"), true), "test");
        assert_eq!(
            window_title_for_channel(Some("prod"), true),
            "Degrau (teste)"
        );

        // Qualquer outro valor em debug ou release é canal de teste
        for channel in [
            None,
            Some(""),
            Some("dev"),
            Some("test"),
            Some("teste"),
            Some("PROD"),
            Some("prod "),
            Some(" prod"),
            Some("production"),
        ] {
            for is_debug in [true, false] {
                assert!(
                    !is_prod_channel(channel, is_debug),
                    "canal={channel:?}, is_debug={is_debug} não pode ser prod"
                );
                assert_eq!(build_channel_name(channel, is_debug), "test");
                assert_eq!(
                    window_title_for_channel(channel, is_debug),
                    "Degrau (teste)"
                );
            }
        }
    }

    #[test]
    fn resolve_app_data_dir_pure_channel_matrix_without_touching_real_disk() {
        // Caminhos puramente sintéticos (inexistentes no disco real)
        let (base, real_dir, custom_dir) = if cfg!(windows) {
            (
                PathBuf::from(r"Z:\__degrau_virtual_appdata__"),
                PathBuf::from(r"Z:\__degrau_virtual_appdata__\com.degrau.desktop"),
                PathBuf::from(r"Z:\__degrau_virtual_custom__\isolated"),
            )
        } else {
            (
                PathBuf::from("/__degrau_virtual_appdata__"),
                PathBuf::from("/__degrau_virtual_appdata__/com.degrau.desktop"),
                PathBuf::from("/__degrau_virtual_custom__/isolated"),
            )
        };
        let dev_dir = base.join("com.degrau.desktop.dev");
        let custom_str = custom_dir.to_string_lossy().to_string();
        let real_str = real_dir.to_string_lossy().to_string();
        let dotdot_real = base
            .join("other")
            .join("..")
            .join("com.degrau.desktop")
            .to_string_lossy()
            .to_string();
        let sub_real = real_dir.join("sub").to_string_lossy().to_string();

        // 1. Sem DEGRAU_DATA_DIR: matriz (canal x debug/release)
        let channels: &[Option<&str>] = &[
            None,
            Some(""),
            Some("dev"),
            Some("test"),
            Some("PROD"),
            Some("prod "),
            Some("prod"),
        ];
        for &channel in channels {
            for is_debug in [true, false] {
                let resolved = resolve_app_data_dir(&real_dir, None, is_debug, channel)
                    .expect("resolução sem override deve sempre retornar Ok");
                if !is_debug && channel == Some("prod") {
                    assert_eq!(
                        resolved, real_dir,
                        "Somente release + channel='prod' deve usar real_dir"
                    );
                } else {
                    assert_eq!(
                        resolved, dev_dir,
                        "channel={channel:?}, is_debug={is_debug} deve usar com.degrau.desktop.dev"
                    );
                    assert_ne!(resolved, real_dir);
                }
            }
        }

        // 2. Com DEGRAU_DATA_DIR válido: precedência máxima em qualquer (canal x debug/release)
        for &channel in channels {
            for is_debug in [true, false] {
                let resolved =
                    resolve_app_data_dir(&real_dir, Some(&custom_str), is_debug, channel)
                        .expect("DEGRAU_DATA_DIR absoluto isolado deve ter precedência");
                assert_eq!(resolved, custom_dir);
            }
        }

        // 3. DEGRAU_DATA_DIR inválido (vazio, relativo, igual/dentro do real) é recusado em todos os casos
        let invalid_overrides = [
            "   ",
            "relative/path",
            real_str.as_str(),
            dotdot_real.as_str(),
            sub_real.as_str(),
        ];
        for &channel in channels {
            for is_debug in [true, false] {
                for invalid in invalid_overrides {
                    assert!(
                        resolve_app_data_dir(&real_dir, Some(invalid), is_debug, channel).is_err(),
                        "DEGRAU_DATA_DIR='{invalid}' deve ser recusado para channel={channel:?}, is_debug={is_debug}"
                    );
                }
            }
        }

        #[cfg(windows)]
        {
            let upper_real = real_str.to_uppercase();
            assert!(
                resolve_app_data_dir(&real_dir, Some(&upper_real), false, Some("prod")).is_err(),
                "Comparação no Windows deve ser insensível a maiúsculas/minúsculas"
            );
        }
    }

    #[test]
    fn resolve_app_data_dir_rejects_existing_file_in_temp_dir() {
        let base =
            std::env::temp_dir().join(format!("degrau_data_dir_file_test_{}", std::process::id()));
        let real_dir = base.join("com.degrau.desktop");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("criar diretório base temporário");

        let file_path = base.join("not-a-dir.txt");
        std::fs::write(&file_path, b"x").expect("criar arquivo temporário");
        let file_str = file_path.to_string_lossy().to_string();

        for is_debug in [true, false] {
            for channel in [None, Some("prod")] {
                assert!(
                    resolve_app_data_dir(&real_dir, Some(&file_str), is_debug, channel).is_err(),
                    "Arquivo existente não pode ser usado como DEGRAU_DATA_DIR"
                );
            }
        }

        let _ = std::fs::remove_dir_all(&base);
    }
}
