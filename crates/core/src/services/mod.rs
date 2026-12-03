pub mod block;
pub mod seed;

use crate::domain::{
    AppStatus, AuditLogEntry, CreateAuditLogInput, CreateStudentInput, Setting, Student,
};
use crate::error::{CoreError, Result};
use crate::services::block::PendingBlockStore;
use crate::services::seed::{FixedSeedSource, SeedSource};
use crate::store::{run_in_tx, StoreBundle, TransactionPolicy};
use chrono::Utc;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub const SETTING_THEME_PREFERENCE: &str = "ui.theme_preference";

#[derive(Clone)]
pub struct CoreServices {
    pub stores: StoreBundle,
    pub(crate) seed_source: Arc<dyn SeedSource>,
    pub(crate) pending_blocks: Arc<Mutex<PendingBlockStore>>,
}

impl CoreServices {
    pub fn new(stores: StoreBundle) -> Self {
        Self::with_seed_source(stores, Arc::new(FixedSeedSource::stepping(1)))
    }

    pub fn with_seed_source(stores: StoreBundle, seed_source: Arc<dyn SeedSource>) -> Self {
        Self {
            stores,
            seed_source,
            pending_blocks: Arc::new(Mutex::new(PendingBlockStore::default())),
        }
    }

    pub async fn get_app_status(&self, app_version: &str) -> Result<AppStatus> {
        let student_count = self.stores.students.count_active().await?;
        let theme_preference = self
            .stores
            .settings
            .get(SETTING_THEME_PREFERENCE)
            .await?
            .map(|s| s.setting_value);

        Ok(AppStatus {
            app_version: app_version.to_string(),
            database_ready: true,
            student_count,
            theme_preference,
        })
    }

    /// Lista alunos ativos (fluxo mínimo provisório da Fase 3; cadastro completo na Fase 4).
    pub async fn list_students(&self) -> Result<Vec<Student>> {
        self.stores.students.list(false).await
    }

    /// Cria um aluno mínimo (fluxo provisório da Fase 3; cadastro completo e nivelamento na Fase 4).
    pub async fn create_student(&self, input: &CreateStudentInput) -> Result<Student> {
        let trimmed_name = input.name.trim();
        if trimmed_name.is_empty() || trimmed_name.len() > 80 {
            return Err(CoreError::Validation(
                "O nome do aluno deve ter entre 1 e 80 caracteres.".to_string(),
            ));
        }
        if let Some(year) = input.birth_year {
            if !(1900..=2100).contains(&year) {
                return Err(CoreError::Validation(
                    "Ano de nascimento fora do intervalo válido.".to_string(),
                ));
            }
        }

        let now = Utc::now().to_rfc3339();
        let student = Student {
            id: Uuid::now_v7().to_string(),
            name: trimmed_name.to_string(),
            birth_year: input.birth_year,
            active: true,
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
        };

        if let Some(tx_manager) = &self.stores.tx_manager {
            let s = student.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx_stores| {
                    let s = s.clone();
                    Box::pin(async move {
                        let created = tx_stores.students().create(&s).await?;
                        tx_stores
                            .audit()
                            .record(&CreateAuditLogInput {
                                action: "student.created".to_string(),
                                entity: "student".to_string(),
                                entity_id: Some(created.id.clone()),
                            })
                            .await?;
                        Ok(created)
                    })
                },
            )
            .await
        } else {
            let created = self.stores.students.create(&student).await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "student.created".to_string(),
                    entity: "student".to_string(),
                    entity_id: Some(created.id.clone()),
                })
                .await?;
            Ok(created)
        }
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<Setting>> {
        let normalized_key = validate_setting_key(key)?;
        self.stores.settings.get(normalized_key).await
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<Setting> {
        let normalized_key = validate_setting_key(key)?.to_string();
        if value.len() > 4096 {
            return Err(CoreError::Validation(
                "Valor da configuração excede o tamanho máximo permitido.".to_string(),
            ));
        }

        let now = Utc::now().to_rfc3339();
        let setting = Setting {
            id: Uuid::now_v7().to_string(),
            setting_key: normalized_key.clone(),
            setting_value: value.to_string(),
            created_at: now.clone(),
            updated_at: now,
        };

        if let Some(tx_manager) = &self.stores.tx_manager {
            let setting_for_tx = setting.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx_stores| {
                    let s = setting_for_tx.clone();
                    Box::pin(async move {
                        let saved = tx_stores.settings().set(&s).await?;
                        tx_stores
                            .audit()
                            .record(&CreateAuditLogInput {
                                action: "setting.updated".to_string(),
                                entity: "setting".to_string(),
                                entity_id: Some(saved.id.clone()),
                            })
                            .await?;
                        Ok(saved)
                    })
                },
            )
            .await
        } else {
            let saved = self.stores.settings.set(&setting).await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "setting.updated".to_string(),
                    entity: "setting".to_string(),
                    entity_id: Some(saved.id.clone()),
                })
                .await?;
            Ok(saved)
        }
    }

    pub async fn list_recent_audit_logs(&self, limit: u32) -> Result<Vec<AuditLogEntry>> {
        let clamped = limit.clamp(1, 200);
        self.stores.audit.list_recent(clamped).await
    }
}

fn validate_setting_key(key: &str) -> Result<&str> {
    let trimmed = key.trim();
    if trimmed.is_empty() || trimmed.len() > 120 {
        return Err(CoreError::Validation(
            "A chave de configuração deve ter entre 1 e 120 caracteres.".to_string(),
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(CoreError::Validation(
            "A chave de configuração contém caracteres inválidos.".to_string(),
        ));
    }
    Ok(trimmed)
}
