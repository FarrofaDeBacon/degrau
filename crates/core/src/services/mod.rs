pub mod backup;
pub mod block;
pub mod catalog;
pub mod clock;
pub mod daily;
pub mod panel;
pub mod placement;
pub mod reports;
pub mod seed;
pub mod students;
pub mod worksheets;

use crate::domain::{AppStatus, AuditLogEntry, CreateAuditLogInput, Setting};
use crate::error::{CoreError, Result};
use crate::services::backup::PendingRestoreStore;
use crate::services::block::PendingBlockStore;
use crate::services::clock::{format_utc_rfc3339, Clock, SystemClock};
use crate::services::panel::{Argon2PinHasher, PendingPanelSessions, PinHasher};
use crate::services::placement::PendingPlacementStore;
use crate::services::seed::{FixedSeedSource, SeedSource};
use crate::store::{run_in_tx, StoreBundle, TransactionPolicy};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub const SETTING_THEME_PREFERENCE: &str = "ui.theme_preference";

#[derive(Clone)]
pub struct CoreServices {
    pub stores: StoreBundle,
    pub(crate) seed_source: Arc<dyn SeedSource>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) pin_hasher: Arc<dyn PinHasher>,
    pub(crate) pending_blocks: Arc<Mutex<PendingBlockStore>>,
    pub(crate) pending_placements: Arc<Mutex<PendingPlacementStore>>,
    pub(crate) pending_restores: Arc<Mutex<PendingRestoreStore>>,
    pub(crate) panel_sessions: Arc<Mutex<PendingPanelSessions>>,
}

impl CoreServices {
    pub fn new(stores: StoreBundle) -> Self {
        Self::with_seed_and_clock(
            stores,
            Arc::new(FixedSeedSource::stepping(1)),
            Arc::new(SystemClock),
        )
    }

    pub fn with_seed_source(stores: StoreBundle, seed_source: Arc<dyn SeedSource>) -> Self {
        Self::with_seed_and_clock(stores, seed_source, Arc::new(SystemClock))
    }

    pub fn with_seed_and_clock(
        stores: StoreBundle,
        seed_source: Arc<dyn SeedSource>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self::with_seed_clock_and_hasher(
            stores,
            seed_source,
            clock,
            Arc::new(Argon2PinHasher::production()),
        )
    }

    pub fn with_seed_clock_and_hasher(
        stores: StoreBundle,
        seed_source: Arc<dyn SeedSource>,
        clock: Arc<dyn Clock>,
        pin_hasher: Arc<dyn PinHasher>,
    ) -> Self {
        Self {
            stores,
            seed_source,
            clock,
            pin_hasher,
            pending_blocks: Arc::new(Mutex::new(PendingBlockStore::default())),
            pending_placements: Arc::new(Mutex::new(PendingPlacementStore::default())),
            pending_restores: Arc::new(Mutex::new(PendingRestoreStore::default())),
            panel_sessions: Arc::new(Mutex::new(PendingPanelSessions::default())),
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

        let now = format_utc_rfc3339(self.clock.now_unix_seconds());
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
