use crate::domain::{
    CreateAuditLogInput, Setting, StudentProgressRecord, TrackStatusItem, TrackUnlockReason,
};
use crate::engine::{StageId, Track};
use crate::error::{CoreError, Result};
use crate::levels::{self, Prerequisite, TrackInfo};
use crate::progress::Outcome;
use crate::services::clock::format_utc_rfc3339;
use crate::services::CoreServices;
use crate::store::{run_in_tx, TransactionPolicy};
use std::collections::HashMap;
use uuid::Uuid;

pub const SETTING_TRACK_UNLOCK_PREFIX: &str = "track_unlock:";
pub const SETTING_INTRO_SEEN_PREFIX: &str = "intro_seen:";

pub fn track_unlock_setting_key(student_id: &str, track: Track) -> String {
    format!(
        "{SETTING_TRACK_UNLOCK_PREFIX}{student_id}:{}",
        track.as_str()
    )
}

pub fn intro_seen_setting_key(student_id: &str, stage_id: &StageId) -> String {
    format!("{SETTING_INTRO_SEEN_PREFIX}{student_id}:{stage_id}")
}

fn make_setting(key: &str, value: &str, now_iso: &str) -> Setting {
    Setting {
        id: Uuid::now_v7().to_string(),
        setting_key: key.to_string(),
        setting_value: value.to_string(),
        created_at: now_iso.to_string(),
        updated_at: now_iso.to_string(),
    }
}

impl CoreServices {
    /// Retorna o catálogo unificado de trilhas na ordem canônica (ADR-0008).
    pub fn list_track_catalog(&self) -> Vec<TrackInfo> {
        levels::track_catalog()
    }

    /// Retorna o estado de liberação de todas as trilhas do catálogo para o aluno informado.
    pub async fn get_track_status(&self, student_id: &str) -> Result<Vec<TrackStatusItem>> {
        let sid = self.ensure_student_exists_for_panel(student_id).await?;
        let catalog = levels::track_catalog();

        let stored_progress = self.stores.progress.list_by_student(&sid).await?;
        let mut progress_by_track: HashMap<Track, StudentProgressRecord> =
            HashMap::with_capacity(catalog.len());
        for rec in stored_progress {
            progress_by_track.insert(rec.track, rec);
        }

        // Verifica conclusão de trilhas que aparecem como pré-requisito
        let mut completed_tracks: HashMap<Track, bool> = HashMap::with_capacity(catalog.len());
        for info in &catalog {
            let Some(rec) = progress_by_track.get(&info.track) else {
                completed_tracks.insert(info.track, false);
                continue;
            };
            let is_completed = if rec.current_stage_id == levels::last_stage(info.track) {
                let recent = self
                    .stores
                    .blocks
                    .list_recent_blocks(&sid, Some(info.track), 1)
                    .await?;
                recent.into_iter().next().is_some_and(|b| {
                    b.stage_id == rec.current_stage_id && b.outcome == Outcome::Advance
                })
            } else {
                false
            };
            completed_tracks.insert(info.track, is_completed);
        }

        let mut result = Vec::with_capacity(catalog.len());
        for info in catalog {
            let mut missing: Vec<Prerequisite> = Vec::new();
            for req in &info.prerequisites {
                let req_met = match progress_by_track.get(&req.track) {
                    Some(rec) => {
                        rec.current_stage_id.number >= req.min_stage_index
                            || completed_tracks.get(&req.track).copied().unwrap_or(false)
                    }
                    None => false,
                };
                if !req_met {
                    missing.push(req.clone());
                }
            }

            if missing.is_empty() {
                result.push(TrackStatusItem {
                    track: info.track,
                    unlocked: true,
                    reason: TrackUnlockReason::PrerequisiteMet,
                    missing: Vec::new(),
                });
                continue;
            }

            if progress_by_track.contains_key(&info.track) {
                result.push(TrackStatusItem {
                    track: info.track,
                    unlocked: true,
                    reason: TrackUnlockReason::HasProgress,
                    missing: Vec::new(),
                });
                continue;
            }

            let unlock_key = track_unlock_setting_key(&sid, info.track);
            let parent_unlocked = self
                .stores
                .settings
                .get(&unlock_key)
                .await?
                .is_some_and(|s| s.setting_value.trim() == "1");

            if parent_unlocked {
                result.push(TrackStatusItem {
                    track: info.track,
                    unlocked: true,
                    reason: TrackUnlockReason::ParentUnlocked,
                    missing: Vec::new(),
                });
            } else {
                result.push(TrackStatusItem {
                    track: info.track,
                    unlocked: false,
                    reason: TrackUnlockReason::Locked,
                    missing,
                });
            }
        }

        Ok(result)
    }

    pub(crate) async fn require_track_unlocked(
        &self,
        student_id: &str,
        track: Track,
    ) -> Result<()> {
        let statuses = self.get_track_status(student_id).await?;
        let unlocked = statuses
            .into_iter()
            .find(|item| item.track == track)
            .is_some_and(|item| item.unlocked);
        if !unlocked {
            return Err(CoreError::track_locked(track));
        }
        Ok(())
    }

    /// Libera ou remove a liberação manual de uma trilha para o aluno (exige sessão do Painel dos Pais).
    pub async fn set_track_unlocked(
        &self,
        token: &str,
        student_id: &str,
        track: Track,
        unlocked: bool,
    ) -> Result<TrackStatusItem> {
        self.validate_and_touch_panel_token(token)?;
        let sid = self.ensure_student_exists_for_panel(student_id).await?;
        let key = track_unlock_setting_key(&sid, track);
        let now_iso = format_utc_rfc3339(self.clock.now_unix_seconds());
        let audit_action = if unlocked {
            "track.manual_unlocked"
        } else {
            "track.manual_locked"
        };

        if let Some(tx_manager) = &self.stores.tx_manager {
            let sid_clone = sid.clone();
            let key_clone = key.clone();
            let now_clone = now_iso.clone();
            let action = audit_action.to_string();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let sid_clone = sid_clone.clone();
                    let key_clone = key_clone.clone();
                    let now_clone = now_clone.clone();
                    let action = action.clone();
                    Box::pin(async move {
                        if unlocked {
                            let setting = make_setting(&key_clone, "1", &now_clone);
                            tx.settings().set(&setting).await?;
                        } else {
                            tx.settings().delete(&key_clone).await?;
                        }
                        tx.audit()
                            .record(&CreateAuditLogInput {
                                action,
                                entity: "student".to_string(),
                                entity_id: Some(sid_clone),
                            })
                            .await?;
                        Ok(())
                    })
                },
            )
            .await?;
        } else {
            if unlocked {
                let setting = make_setting(&key, "1", &now_iso);
                self.stores.settings.set(&setting).await?;
            } else {
                self.stores.settings.delete(&key).await?;
            }
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: audit_action.to_string(),
                    entity: "student".to_string(),
                    entity_id: Some(sid.clone()),
                })
                .await?;
        }

        let statuses = self.get_track_status(&sid).await?;
        statuses
            .into_iter()
            .find(|item| item.track == track)
            .ok_or_else(|| {
                CoreError::Internal(format!(
                    "Trilha '{}' não encontrada no catálogo após atualização.",
                    track.as_str()
                ))
            })
    }

    pub(crate) async fn is_stage_intro_seen(
        &self,
        student_id: &str,
        stage_id: &StageId,
    ) -> Result<bool> {
        let key = intro_seen_setting_key(student_id, stage_id);
        Ok(self
            .stores
            .settings
            .get(&key)
            .await?
            .is_some_and(|s| s.setting_value.trim() == "1"))
    }

    /// Marca de forma idempotente que o aluno já viu o cartão de exemplo resolvido da etapa.
    pub async fn mark_stage_intro_seen(&self, student_id: &str, stage_id: &StageId) -> Result<()> {
        self.require_active_student(student_id).await?;
        stage_id.validate()?;

        let trimmed_id = student_id.trim();
        let key = intro_seen_setting_key(trimmed_id, stage_id);
        let now_iso = format_utc_rfc3339(self.clock.now_unix_seconds());
        let setting = make_setting(&key, "1", &now_iso);
        self.stores.settings.set(&setting).await?;
        Ok(())
    }
}
