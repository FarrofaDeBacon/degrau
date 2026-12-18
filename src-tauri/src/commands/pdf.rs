use crate::{map_core_err, AppState};
use degrau_core::{PdfExportKind, PdfExportResult};
use serde::Deserialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use std::path::{Path, PathBuf};
use uuid::Uuid;

#[cfg(windows)]
use crate::{is_prod_channel, BUILD_CHANNEL_RAW};
#[cfg(windows)]
use degrau_core::ExportedPdfFile;
#[cfg(windows)]
use std::sync::{Arc, Mutex};
#[cfg(windows)]
use std::time::Duration;
#[cfg(windows)]
use tauri::{Listener, WebviewUrl, WebviewWindowBuilder};

pub const ENV_DEGRAU_PDF_EXPORT_DIR: &str = "DEGRAU_PDF_EXPORT_DIR";

#[cfg(windows)]
const A4_WIDTH_INCHES: f64 = 210.0 / 25.4;
#[cfg(windows)]
const A4_HEIGHT_INCHES: f64 = 297.0 / 25.4;

#[derive(Debug, Deserialize)]
pub struct ExportWorksheetPdfsPayload {
    pub worksheet_ids: Vec<String>,
    pub kind: PdfExportKind,
}

#[cfg(windows)]
#[derive(Debug, Deserialize)]
struct PrintReadyEventPayload {
    token: String,
    #[serde(default = "default_true")]
    ok: bool,
    #[serde(default)]
    error: Option<String>,
}

#[cfg(windows)]
const fn default_true() -> bool {
    true
}

async fn pick_folder_dialog(app: &AppHandle, title: &str) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(title)
        .pick_folder(move |folder_path| {
            let _ = tx.send(folder_path);
        });

    let chosen = rx
        .await
        .map_err(|_| "Não foi possível abrir o seletor de pastas.".to_string())?;

    let Some(file_path) = chosen else {
        return Ok(None);
    };

    let dir = file_path
        .into_path()
        .map_err(|_| "A pasta escolhida não possui caminho local válido.".to_string())?;

    Ok(Some(dir.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn get_pdf_export_folder(state: State<'_, AppState>) -> Result<Option<String>, String> {
    state
        .services
        .get_pdf_export_folder()
        .await
        .map_err(map_core_err)
}

#[tauri::command]
pub async fn choose_pdf_export_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let Some(folder) =
        pick_folder_dialog(&app, "Escolher pasta para salvar PDFs do Degrau").await?
    else {
        return Ok(None);
    };

    let saved = state
        .services
        .set_pdf_export_folder(&folder)
        .await
        .map_err(map_core_err)?;

    Ok(Some(saved))
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn export_worksheet_pdfs(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _payload: ExportWorksheetPdfsPayload,
) -> Result<Option<PdfExportResult>, String> {
    Err(
        "[pdf:pdf_export_unsupported] A exportação direta de PDF está disponível apenas no Windows."
            .to_string(),
    )
}

/// Resolve o override `DEGRAU_PDF_EXPORT_DIR` **exclusivamente** no canal de teste.
/// Em builds `prod` (`is_prod == true`), devolve sempre `Ok(None)`, ignorando a variável.
pub fn resolve_test_channel_pdf_dir_override_for(
    is_prod: bool,
    raw_env: Option<&str>,
) -> Result<Option<PathBuf>, String> {
    if is_prod {
        return Ok(None);
    }
    let Some(raw) = raw_env else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let dir = PathBuf::from(trimmed);
    if !dir.is_absolute() {
        return Err(format!(
            "{ENV_DEGRAU_PDF_EXPORT_DIR} deve ser um caminho absoluto: '{trimmed}'."
        ));
    }
    std::fs::create_dir_all(&dir).map_err(|e| {
        format!(
            "Não foi possível preparar a pasta de exportação ({}): {e}",
            dir.display()
        )
    })?;
    Ok(Some(dir))
}

#[cfg(windows)]
fn resolve_test_channel_pdf_dir_override() -> Result<Option<PathBuf>, String> {
    let raw = std::env::var(ENV_DEGRAU_PDF_EXPORT_DIR).ok();
    resolve_test_channel_pdf_dir_override_for(
        is_prod_channel(BUILD_CHANNEL_RAW, cfg!(debug_assertions)),
        raw.as_deref(),
    )
}

/// Valida que a pasta de destino existe, é um diretório e aceita gravação de arquivos
/// antes de abrir qualquer janela oculta de renderização. Falha com mensagem calma
/// caso a pasta não exista, aponte para arquivo, não tenha permissão ou não tenha espaço.
pub fn validate_export_target_dir(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Err(format!(
            "A pasta escolhida para salvar PDFs não existe mais ({}). Escolha outra pasta em Configurações.",
            dir.display()
        ));
    }
    if !dir.is_dir() {
        return Err(format!(
            "O caminho escolhido para salvar PDFs não é uma pasta válida ({}). Escolha outra pasta em Configurações.",
            dir.display()
        ));
    }
    let probe_path = dir.join(format!(".degrau-pdf-write-check-{}.tmp", Uuid::now_v7()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe_path)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe_path);
            Ok(())
        }
        Err(err) => Err(format!(
            "Não foi possível gravar na pasta escolhida ({}). Verifique permissões ou espaço em disco e tente outra pasta. Detalhe: {err}",
            dir.display()
        )),
    }
}

#[cfg(windows)]
async fn render_route_to_pdf(
    app: &AppHandle,
    route_path: &str,
    token: &str,
    dest_path: &PathBuf,
) -> Result<u64, String> {
    use std::os::windows::ffi::OsStrExt;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment6, ICoreWebView2_7, COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT,
    };
    use webview2_com::PrintToPdfCompletedHandler;
    use windows_core::{Interface, PCWSTR};

    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
    let ready_tx = Arc::new(Mutex::new(Some(ready_tx)));
    let expected_token = token.to_string();
    let ready_tx_listener = Arc::clone(&ready_tx);

    let event_id = app.listen("print-ready", move |event| {
        if let Ok(parsed) = serde_json::from_str::<PrintReadyEventPayload>(event.payload()) {
            if parsed.token == expected_token {
                if let Ok(mut guard) = ready_tx_listener.lock() {
                    if let Some(tx) = guard.take() {
                        let res = if parsed.ok {
                            Ok(())
                        } else {
                            Err(parsed
                                .error
                                .unwrap_or_else(|| "Falha ao preparar a folha para PDF.".into()))
                        };
                        let _ = tx.send(res);
                    }
                }
            }
        }
    });

    let label = format!("pdf-export-{}", Uuid::now_v7());
    let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(route_path.into()))
        .title("Degrau PDF")
        .inner_size(794.0, 1123.0)
        .visible(false)
        .skip_taskbar(true)
        .decorations(false)
        .focused(false);

    // Reutiliza exatamente os mesmos additionalBrowserArgs da janela principal
    // (tauri.conf.json): no WebView2, divergir opções de ambiente no mesmo
    // user_data_folder causa HRESULT 0x8007139F (ERROR_INVALID_STATE), e manter
    // as flags preserva também o isolamento offline (--host-resolver-rules).
    if let Some(args) = app
        .config()
        .app
        .windows
        .first()
        .and_then(|w| w.additional_browser_args.as_deref())
    {
        builder = builder.additional_browser_args(args);
    }

    let win_res = builder.build();

    let win = match win_res {
        Ok(w) => w,
        Err(err) => {
            app.unlisten(event_id);
            return Err(format!(
                "Não foi possível preparar a janela de exportação de PDF: {err}"
            ));
        }
    };

    let ready_outcome = tokio::time::timeout(Duration::from_secs(20), ready_rx).await;
    app.unlisten(event_id);

    match ready_outcome {
        Ok(Ok(Ok(()))) => {}
        Ok(Ok(Err(msg))) => {
            let _ = win.destroy();
            return Err(msg);
        }
        Ok(Err(_)) => {
            let _ = win.destroy();
            return Err("A janela de exportação foi encerrada antes de ficar pronta.".to_string());
        }
        Err(_) => {
            let _ = win.destroy();
            return Err(
                "Tempo esgotado aguardando a folha carregar para exportar PDF.".to_string(),
            );
        }
    }

    let (pdf_tx, pdf_rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
    let pdf_tx = Arc::new(Mutex::new(Some(pdf_tx)));
    let wide_path: Vec<u16> = dest_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let pdf_tx_outer = Arc::clone(&pdf_tx);

    let invoke_res = win.with_webview(move |webview| {
        let send_err = |msg: String| {
            if let Ok(mut guard) = pdf_tx_outer.lock() {
                if let Some(tx) = guard.take() {
                    let _ = tx.send(Err(msg));
                }
            }
        };

        let controller = webview.controller();
        let core = match unsafe { controller.CoreWebView2() } {
            Ok(c) => c,
            Err(e) => {
                send_err(format!("Falha ao obter CoreWebView2: {e}"));
                return;
            }
        };

        let webview7: ICoreWebView2_7 = match core.cast() {
            Ok(w) => w,
            Err(e) => {
                send_err(format!(
                    "Versão do WebView2 sem suporte a PrintToPdf (ICoreWebView2_7): {e}"
                ));
                return;
            }
        };

        let env6: ICoreWebView2Environment6 = match webview.environment().cast() {
            Ok(env) => env,
            Err(e) => {
                send_err(format!(
                    "Versão do WebView2 sem suporte a PrintSettings (ICoreWebView2Environment6): {e}"
                ));
                return;
            }
        };

        let print_settings = match unsafe { env6.CreatePrintSettings() } {
            Ok(ps) => ps,
            Err(e) => {
                send_err(format!("Falha ao criar configurações de PDF: {e}"));
                return;
            }
        };

        let config_res: windows_core::Result<()> = (|| unsafe {
            print_settings.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT)?;
            print_settings.SetPageWidth(A4_WIDTH_INCHES)?;
            print_settings.SetPageHeight(A4_HEIGHT_INCHES)?;
            print_settings.SetMarginTop(0.0)?;
            print_settings.SetMarginBottom(0.0)?;
            print_settings.SetMarginLeft(0.0)?;
            print_settings.SetMarginRight(0.0)?;
            print_settings.SetScaleFactor(1.0)?;
            print_settings.SetShouldPrintHeaderAndFooter(false)?;
            print_settings.SetShouldPrintBackgrounds(false)?;
            Ok(())
        })();
        if let Err(e) = config_res {
            send_err(format!("Falha ao configurar página A4 do PDF: {e}"));
            return;
        }

        let pdf_tx_cb = Arc::clone(&pdf_tx_outer);
        let handler = PrintToPdfCompletedHandler::create(Box::new(move |hr_res, is_successful| {
            let outcome = match hr_res {
                Ok(()) if is_successful => Ok(()),
                Ok(()) => Err("O WebView2 não conseguiu gravar o arquivo PDF.".to_string()),
                Err(e) => Err(format!("Erro ao gerar arquivo PDF: {e}")),
            };
            if let Ok(mut guard) = pdf_tx_cb.lock() {
                if let Some(tx) = guard.take() {
                    let _ = tx.send(outcome);
                }
            }
            Ok(())
        }));

        let call_res = unsafe {
            webview7.PrintToPdf(
                PCWSTR::from_raw(wide_path.as_ptr()),
                &print_settings,
                &handler,
            )
        };
        if let Err(e) = call_res {
            send_err(format!("Falha ao iniciar PrintToPdf no WebView2: {e}"));
        }
    });

    if let Err(e) = invoke_res {
        let _ = win.destroy();
        return Err(format!("Falha ao acessar WebView2 para PDF: {e}"));
    }

    let pdf_outcome = tokio::time::timeout(Duration::from_secs(30), pdf_rx).await;
    let _ = win.destroy();

    match pdf_outcome {
        Ok(Ok(Ok(()))) => {}
        Ok(Ok(Err(msg))) => return Err(msg),
        Ok(Err(_)) => {
            return Err("A exportação de PDF foi interrompida antes de concluir.".to_string());
        }
        Err(_) => {
            return Err("Tempo esgotado ao gravar o arquivo PDF.".to_string());
        }
    }

    let meta = std::fs::metadata(dest_path).map_err(|e| {
        format!(
            "O arquivo PDF foi gerado, mas não pôde ser conferido no disco ({}): {e}",
            dest_path.display()
        )
    })?;
    Ok(meta.len())
}

#[cfg(windows)]
#[tauri::command]
pub async fn export_worksheet_pdfs(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ExportWorksheetPdfsPayload,
) -> Result<Option<PdfExportResult>, String> {
    let plan = state
        .services
        .plan_pdf_export(&payload.worksheet_ids, payload.kind)
        .await
        .map_err(map_core_err)?;

    let target_dir: PathBuf = if let Some(override_dir) = resolve_test_channel_pdf_dir_override()? {
        override_dir
    } else {
        let saved = state
            .services
            .get_pdf_export_folder()
            .await
            .map_err(map_core_err)?;
        let existing_valid = saved.as_deref().map(PathBuf::from).filter(|p| p.is_dir());

        if let Some(dir) = existing_valid {
            dir
        } else {
            let Some(chosen) =
                pick_folder_dialog(&app, "Escolher pasta para salvar PDFs do Degrau").await?
            else {
                return Ok(None);
            };
            let persisted = state
                .services
                .set_pdf_export_folder(&chosen)
                .await
                .map_err(map_core_err)?;
            PathBuf::from(persisted)
        }
    };

    validate_export_target_dir(&target_dir)?;

    let kind_param = match payload.kind {
        PdfExportKind::Sheet => "sheet",
        PdfExportKind::AnswerKey => "answer_key",
    };

    let mut exported_files = Vec::with_capacity(plan.len());
    for (ws_id, file_name) in plan {
        let token = Uuid::now_v7().to_string();
        let route_path =
            format!("/worksheets/pdf-render?id={ws_id}&kind={kind_param}&token={token}");
        let dest_path = target_dir.join(&file_name);
        let size_bytes = render_route_to_pdf(&app, &route_path, &token, &dest_path).await?;
        exported_files.push(ExportedPdfFile {
            file_name,
            size_bytes,
        });
    }

    Ok(Some(PdfExportResult {
        folder: target_dir.to_string_lossy().to_string(),
        files: exported_files,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::is_prod_channel;

    #[test]
    fn pdf_export_dir_override_is_strictly_ignored_in_prod_channel() {
        let tmp = std::env::temp_dir().join(format!("degrau-prod-ignore-{}", Uuid::now_v7()));
        let tmp_str = tmp.to_string_lossy().to_string();

        // Em canal prod (release + DEGRAU_CHANNEL="prod"), nunca aceita override nem cria pasta.
        assert!(is_prod_channel(Some("prod"), false));
        let prod_res = resolve_test_channel_pdf_dir_override_for(
            is_prod_channel(Some("prod"), false),
            Some(&tmp_str),
        );
        assert_eq!(prod_res, Ok(None));
        assert!(!tmp.exists(), "prod não deve criar a pasta do override");

        // No canal teste (DEGRAU_CHANNEL ausente ou debug), rejeita caminho relativo e aceita absoluto.
        assert!(!is_prod_channel(None, false));
        let rel_err = resolve_test_channel_pdf_dir_override_for(
            is_prod_channel(None, false),
            Some("pasta/relativa"),
        );
        assert!(rel_err.is_err());

        let blank_res =
            resolve_test_channel_pdf_dir_override_for(is_prod_channel(None, false), Some("   "));
        assert_eq!(blank_res, Ok(None));

        let test_ok =
            resolve_test_channel_pdf_dir_override_for(is_prod_channel(None, false), Some(&tmp_str))
                .expect("canal teste deve aceitar caminho absoluto");
        assert_eq!(test_ok.as_deref(), Some(tmp.as_path()));
        assert!(tmp.is_dir());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn validate_export_target_dir_handles_missing_file_and_writable_dir_calmly() {
        let root = std::env::temp_dir().join(format!("degrau-pdf-dir-check-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&root).unwrap();

        // Pasta inexistente -> erro calmo
        let missing = root.join("nao-existe");
        let err_missing = validate_export_target_dir(&missing).unwrap_err();
        assert!(err_missing.contains("não existe mais"));

        // Caminho apontando para arquivo comum -> erro calmo
        let file_path = root.join("arquivo.txt");
        std::fs::write(&file_path, b"oi").unwrap();
        let err_file = validate_export_target_dir(&file_path).unwrap_err();
        assert!(err_file.contains("não é uma pasta válida"));

        // Pasta válida gravável -> Ok e sem arquivo temporário residual
        validate_export_target_dir(&root).expect("pasta gravável deve passar");
        let entries: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(
            entries.len(),
            1,
            "arquivo de sonda temporário deve ser removido"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
