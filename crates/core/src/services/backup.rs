use crate::domain::{
    BackupCandidate, BackupInfo, BackupResult, BackupStatus, CreateAuditLogInput, RestoreNotice,
    RestoreOutcome, RestoreStaged, Setting, StorageInfo, SupportInfo,
};
use crate::error::{CoreError, Result};
use crate::services::clock::{
    format_utc_rfc3339, local_day_from_rfc3339, local_day_from_unix, validate_tz_offset,
};
use crate::services::CoreServices;
use crate::store::BackupStore;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const SETTING_LAST_BACKUP_AT: &str = "last_backup_at";
pub const SETTING_LAST_RESTORE_AT: &str = "last_restore_at";
pub const SETTING_RESTORE_OUTCOME_PENDING_NOTICE: &str = "restore_outcome_pending_notice";
pub const BACKUP_REMINDER_DAYS: u64 = 14;
pub const MAX_PENDING_RESTORE_TOKENS: usize = 16;

#[derive(Default)]
pub(crate) struct PendingRestoreStore {
    entries: HashMap<String, PathBuf>,
    order: VecDeque<String>,
}

impl PendingRestoreStore {
    pub(crate) fn insert(&mut self, token: String, path: PathBuf) {
        if self.entries.len() >= MAX_PENDING_RESTORE_TOKENS {
            while let Some(oldest) = self.order.pop_front() {
                if self.entries.remove(&oldest).is_some() {
                    break;
                }
            }
        }
        self.entries.insert(token.clone(), path);
        self.order.push_back(token);
    }

    pub(crate) fn take(&mut self, token: &str) -> Option<PathBuf> {
        let removed = self.entries.remove(token);
        if removed.is_some() {
            self.order.retain(|existing| existing != token);
        }
        removed
    }
}

impl CoreServices {
    fn backup_store(&self) -> Result<&dyn BackupStore> {
        self.stores.backup.as_deref().ok_or_else(|| {
            CoreError::Internal("Serviço de backup não está disponível neste ambiente.".to_string())
        })
    }

    async fn upsert_internal_setting(&self, key: &str, value: &str, now: &str) -> Result<()> {
        let setting = Setting {
            id: Uuid::now_v7().to_string(),
            setting_key: key.to_string(),
            setting_value: value.to_string(),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        };
        self.stores.settings.set(&setting).await?;
        Ok(())
    }

    /// Exporta o banco local para `dest` via `BackupStore::backup_to`.
    /// Grava `last_backup_at` e `audit_log` SOMENTE após sucesso.
    /// Retorna apenas o nome do arquivo (`file_name`), nunca o caminho completo.
    pub async fn export_backup_to(&self, dest: &Path) -> Result<BackupResult> {
        let backup_store = self.backup_store()?;
        let size_bytes = backup_store.backup_to(dest).await?;
        let created_at = format_utc_rfc3339(self.clock.now_unix_seconds());

        self.upsert_internal_setting(SETTING_LAST_BACKUP_AT, &created_at, &created_at)
            .await?;

        let _ = self
            .stores
            .audit
            .record(&CreateAuditLogInput {
                action: "backup.exported".to_string(),
                entity: "backup".to_string(),
                entity_id: None,
            })
            .await;

        let file_name = dest
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or("degrau-backup.db")
            .to_string();

        Ok(BackupResult {
            file_name,
            size_bytes,
            created_at,
        })
    }

    /// Inspeciona um arquivo de backup em modo somente leitura sem registrá-lo em memória.
    pub async fn inspect_backup_candidate(&self, path: &Path) -> Result<BackupInfo> {
        let backup_store = self.backup_store()?;
        backup_store.inspect_backup(path).await
    }

    /// Valida o arquivo candidato e registra o caminho em memória sob um token efêmero de uso único.
    /// O caminho do arquivo nunca é devolvido ao frontend.
    pub async fn register_restore_candidate(&self, path: PathBuf) -> Result<BackupCandidate> {
        self.register_restore_candidate_authorized(path, None).await
    }

    /// Valida o arquivo candidato exigindo sessão do painel quando o PIN estiver configurado.
    pub async fn register_restore_candidate_authorized(
        &self,
        path: PathBuf,
        panel_token: Option<&str>,
    ) -> Result<BackupCandidate> {
        self.require_parent_session_if_pin_configured(panel_token)
            .await?;
        let info = self.inspect_backup_candidate(&path).await?;
        let token = Uuid::now_v7().to_string();
        {
            let mut guard = self.pending_restores.lock().map_err(|_| {
                CoreError::Internal("Falha ao acessar candidatos de backup.".into())
            })?;
            guard.insert(token.clone(), path);
        }
        Ok(BackupCandidate { token, info })
    }

    /// Consome o token de uso único, revalida o candidato e prepara `<db>.restore-pending`.
    pub async fn stage_restore_from_token(&self, token: &str) -> Result<RestoreStaged> {
        self.stage_restore_from_token_authorized(token, None).await
    }

    /// Consome o token de uso único exigindo sessão do painel quando o PIN estiver configurado.
    pub async fn stage_restore_from_token_authorized(
        &self,
        token: &str,
        panel_token: Option<&str>,
    ) -> Result<RestoreStaged> {
        self.require_parent_session_if_pin_configured(panel_token)
            .await?;
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Seleção de backup inválida ou expirada. Escolha o arquivo novamente.".to_string(),
            ));
        }

        let path = {
            let mut guard = self.pending_restores.lock().map_err(|_| {
                CoreError::Internal("Falha ao acessar candidatos de backup.".into())
            })?;
            guard.take(trimmed)
        }
        .ok_or_else(|| {
            CoreError::Validation(
                "Seleção de backup inválida ou expirada. Escolha o arquivo novamente.".to_string(),
            )
        })?;

        let backup_store = self.backup_store()?;
        backup_store.stage_restore(&path).await?;

        let _ = self
            .stores
            .audit
            .record(&CreateAuditLogInput {
                action: "backup.restore_staged".to_string(),
                entity: "backup".to_string(),
                entity_id: None,
            })
            .await;

        Ok(RestoreStaged {
            staged: true,
            requires_reopen: true,
        })
    }

    /// Limpa todos os tokens de restauração em memória (simula expiração ao reiniciar o app).
    pub fn clear_pending_restore_tokens(&self) -> Result<()> {
        let mut guard = self
            .pending_restores
            .lock()
            .map_err(|_| CoreError::Internal("Falha ao acessar candidatos de backup.".into()))?;
        guard.entries.clear();
        guard.order.clear();
        Ok(())
    }

    /// Persiste o resultado da aplicação de `.restore-pending` ocorrida no boot.
    pub async fn record_boot_restore_outcome(&self, outcome: &RestoreOutcome) -> Result<()> {
        match outcome {
            RestoreOutcome::NothingPending => Ok(()),
            RestoreOutcome::Applied => {
                let now = format_utc_rfc3339(self.clock.now_unix_seconds());
                self.upsert_internal_setting(SETTING_LAST_RESTORE_AT, &now, &now)
                    .await?;
                let notice_json = serde_json::to_string(&RestoreNotice::Applied).map_err(|e| {
                    CoreError::Internal(format!("Falha ao serializar aviso de restauração: {e}"))
                })?;
                self.upsert_internal_setting(
                    SETTING_RESTORE_OUTCOME_PENDING_NOTICE,
                    &notice_json,
                    &now,
                )
                .await?;
                let _ = self
                    .stores
                    .audit
                    .record(&CreateAuditLogInput {
                        action: "backup.restored".to_string(),
                        entity: "backup".to_string(),
                        entity_id: None,
                    })
                    .await;
                Ok(())
            }
            RestoreOutcome::Discarded { reason } => {
                let now = format_utc_rfc3339(self.clock.now_unix_seconds());
                let notice_json =
                    serde_json::to_string(&RestoreNotice::Discarded { reason: *reason }).map_err(
                        |e| {
                            CoreError::Internal(format!(
                                "Falha ao serializar aviso de descarte de restauração: {e}"
                            ))
                        },
                    )?;
                self.upsert_internal_setting(
                    SETTING_RESTORE_OUTCOME_PENDING_NOTICE,
                    &notice_json,
                    &now,
                )
                .await?;
                let _ = self
                    .stores
                    .audit
                    .record(&CreateAuditLogInput {
                        action: "backup.restore_discarded".to_string(),
                        entity: "backup".to_string(),
                        entity_id: Some(reason.as_str().to_string()),
                    })
                    .await;
                Ok(())
            }
        }
    }

    /// Remove o aviso pendente pós-restauração após a UI exibi-lo ao usuário.
    pub async fn ack_restore_notice(&self) -> Result<()> {
        self.stores
            .settings
            .delete(SETTING_RESTORE_OUTCOME_PENDING_NOTICE)
            .await
    }

    /// Retorna o estado atual do backup, lembrete de 14 dias e eventual aviso pós-restauração.
    pub async fn get_backup_status(&self, tz_offset_minutes: i32) -> Result<BackupStatus> {
        validate_tz_offset(tz_offset_minutes)?;

        let last_backup_at = self
            .stores
            .settings
            .get(SETTING_LAST_BACKUP_AT)
            .await?
            .map(|s| s.setting_value)
            .filter(|v| !v.trim().is_empty());

        let today_local = local_day_from_unix(self.clock.now_unix_seconds(), tz_offset_minutes)?;
        let days_since_backup = last_backup_at
            .as_deref()
            .and_then(|ts| local_day_from_rfc3339(ts, tz_offset_minutes).ok())
            .map(|backup_day| u64::try_from((today_local - backup_day).max(0)).unwrap_or(0));

        let total_blocks = self.stores.blocks.count_all().await?;
        let reminder_due = total_blocks >= 1
            && match days_since_backup {
                None => true,
                Some(days) => days >= BACKUP_REMINDER_DAYS,
            };

        let restore_outcome_pending_notice = self
            .stores
            .settings
            .get(SETTING_RESTORE_OUTCOME_PENDING_NOTICE)
            .await?
            .and_then(|s| serde_json::from_str::<RestoreNotice>(&s.setting_value).ok());

        Ok(BackupStatus {
            last_backup_at,
            days_since_backup,
            reminder_due,
            restore_outcome_pending_notice,
        })
    }

    /// Retorna metadados somente leitura do armazenamento local para a tela de Configurações.
    pub async fn get_storage_info(
        &self,
        db_path: &Path,
        log_dir: &Path,
        app_version: &str,
    ) -> Result<StorageInfo> {
        self.get_storage_info_with_channel(db_path, log_dir, app_version, "test")
            .await
    }

    /// Retorna metadados somente leitura do armazenamento local incluindo o canal de build.
    pub async fn get_storage_info_with_channel(
        &self,
        db_path: &Path,
        log_dir: &Path,
        app_version: &str,
        channel: &str,
    ) -> Result<StorageInfo> {
        let backup_store = self.backup_store()?;
        let db_size_bytes = backup_store.db_size_bytes().await?;
        let schema_version = backup_store.schema_version().await?;

        Ok(StorageInfo {
            db_path: db_path.display().to_string(),
            log_dir: log_dir.display().to_string(),
            db_size_bytes,
            schema_version,
            app_version: app_version.to_string(),
            channel: channel.to_string(),
        })
    }

    /// Monta informações técnicas agregadas para suporte, sem nomes de alunos,
    /// respostas, PIN, códigos de recuperação ou tokens.
    pub async fn get_support_info(
        &self,
        app_version: &str,
        os_info: &str,
        webview_version: Option<&str>,
        log_dir: &Path,
    ) -> Result<SupportInfo> {
        let backup_store = self.backup_store()?;
        let schema_version = backup_store.schema_version().await?;
        let active_students_count = self.stores.students.count_active().await?;
        let blocks_count = self.stores.blocks.count_all().await?;
        let (pending_worksheets_count, graded_worksheets_count) = match &self.stores.reports {
            Some(reports) => reports.count_worksheets_by_status().await?,
            None => (0, 0),
        };
        let last_backup_at = self
            .stores
            .settings
            .get(SETTING_LAST_BACKUP_AT)
            .await?
            .map(|s| s.setting_value)
            .filter(|v| !v.trim().is_empty());

        let clean_webview = webview_version
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string);
        let log_dir_str = log_dir.display().to_string();

        let mut lines = vec![
            "Degrau — Informações para suporte".to_string(),
            format!("Versão do app: {app_version}"),
            format!("Versão do esquema: {schema_version}"),
            format!("Sistema operacional: {os_info}"),
        ];
        if let Some(wv) = &clean_webview {
            lines.push(format!("WebView2: {wv}"));
        }
        lines.push(format!("Alunos ativos: {active_students_count}"));
        lines.push(format!("Blocos concluídos: {blocks_count}"));
        lines.push(format!(
            "Folhas pendentes/corrigidas: {pending_worksheets_count}/{graded_worksheets_count}"
        ));
        lines.push(format!(
            "Último backup: {}",
            last_backup_at.as_deref().unwrap_or("nenhum")
        ));
        lines.push(format!("Pasta de logs: {log_dir_str}"));

        Ok(SupportInfo {
            app_version: app_version.to_string(),
            schema_version,
            os_info: os_info.to_string(),
            webview_version: clean_webview,
            active_students_count,
            blocks_count,
            pending_worksheets_count,
            graded_worksheets_count,
            last_backup_at,
            log_dir: log_dir_str,
            formatted_text: lines.join("\n"),
        })
    }
}
