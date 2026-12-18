use crate::domain::{
    BlockResultRecord, DailyPlan, DailyPlanTrack, SessionOrigin, SessionRecord,
    StudentProgressRecord,
};
use crate::engine::Track;
use crate::error::{CoreError, Result};
use crate::levels;
use crate::progress::Outcome;
use crate::services::clock::{local_day_from_rfc3339, local_day_from_unix, parse_rfc3339_unix};
use crate::services::CoreServices;
use crate::store::SessionStore;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub const SETTING_DAILY_BLOCK_COUNT: &str = "daily_block_count";
pub const DEFAULT_DAILY_BLOCK_COUNT: u32 = 3;
pub const DAILY_BLOCK_COUNT_MIN: u32 = 1;
pub const DAILY_BLOCK_COUNT_MAX: u32 = 6;

/// Entrada pura de uma trilha elegível para a alocação automática de folhas (ADR-0019).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoTrackAllocationInput {
    pub track: Track,
    pub stage_index: u8,
    pub last_practice: Option<(i64, String)>,
}

/// Seleciona a sequência de trilhas para as `total_remaining` folhas automáticas do dia,
/// aplicando repetidamente o mesmo critério de `next_track` (ADR-0019):
/// 1. Quando há >= 2 elegíveis, exclui a última trilha escolhida (iniciando em `last_track_today`),
///    garantindo nunca repetir a mesma trilha em duas escolhas seguidas.
/// 2. Prioriza menor `stage_index`, depois prática mais antiga (`None` antes de qualquer timestamp),
///    e por fim a ordem fixa do catálogo.
/// 3. Atualiza a marca virtual de última prática da trilha escolhida a cada passo.
pub fn allocate_auto_paper_sheets(
    total_remaining: u32,
    last_track_today: Option<Track>,
    candidates: &[AutoTrackAllocationInput],
) -> Vec<Track> {
    if total_remaining == 0 || candidates.is_empty() {
        return Vec::new();
    }

    let mut working: Vec<AutoTrackAllocationInput> = candidates.to_vec();
    let max_existing_ts = working
        .iter()
        .filter_map(|c| c.last_practice.as_ref().map(|(ts, _)| *ts))
        .max()
        .unwrap_or(0);
    let mut virtual_ts = max_existing_ts.saturating_add(1);
    let mut prev_chosen = last_track_today;
    let mut chosen_seq = Vec::with_capacity(total_remaining as usize);

    for step in 0..total_remaining {
        let mut pool_indices: Vec<usize> = if working.len() >= 2 {
            if let Some(prev) = prev_chosen {
                (0..working.len())
                    .filter(|&idx| working[idx].track != prev)
                    .collect()
            } else {
                (0..working.len()).collect()
            }
        } else {
            (0..working.len()).collect()
        };

        if pool_indices.is_empty() {
            pool_indices = (0..working.len()).collect();
        }

        pool_indices.sort_by(|&a_idx, &b_idx| {
            let a = &working[a_idx];
            let b = &working[b_idx];
            a.stage_index
                .cmp(&b.stage_index)
                .then_with(|| a.last_practice.cmp(&b.last_practice))
                .then_with(|| track_fixed_order(a.track).cmp(&track_fixed_order(b.track)))
        });

        let best_idx = pool_indices[0];
        let best_track = working[best_idx].track;
        chosen_seq.push(best_track);
        prev_chosen = Some(best_track);
        working[best_idx].last_practice = Some((virtual_ts, format!("auto-{step:04}")));
        virtual_ts = virtual_ts.saturating_add(1);
    }

    chosen_seq
}

/// Agrupa uma sequência de trilhas alocadas em mapa `track -> quantidade`.
pub fn count_allocated_sheets(sequence: &[Track]) -> HashMap<Track, u32> {
    let mut counts: HashMap<Track, u32> = HashMap::new();
    for &track in sequence {
        *counts.entry(track).or_insert(0) += 1;
    }
    counts
}

fn track_fixed_order(track: Track) -> usize {
    levels::track_catalog_order(track)
}

/// Obtém ou cria a sessão diária de `(student_id, dia_local)` dentro da transação de fechamento.
/// Se a sessão do dia já existir com origem diferente (`screen` vs `paper`), promove para `mixed`.
pub(crate) async fn get_or_create_daily_session(
    sessions: &dyn SessionStore,
    student_id: &str,
    now_unix: i64,
    now_rfc3339: &str,
    tz_offset_minutes: i32,
    block_origin: SessionOrigin,
) -> Result<SessionRecord> {
    let today = local_day_from_unix(now_unix, tz_offset_minutes)?;
    let existing_sessions = sessions.list_by_student(student_id).await?;

    for session in existing_sessions {
        let session_day = local_day_from_rfc3339(&session.started_at, tz_offset_minutes)?;
        if session_day == today {
            let next_origin = if session.origin == block_origin {
                session.origin
            } else {
                SessionOrigin::Mixed
            };
            if next_origin != session.origin {
                return sessions
                    .update_ended_at_and_origin(&session.id, now_rfc3339, next_origin, now_rfc3339)
                    .await;
            }
            return sessions
                .update_ended_at(&session.id, now_rfc3339, now_rfc3339)
                .await;
        }
    }

    let new_session = SessionRecord {
        id: Uuid::now_v7().to_string(),
        student_id: student_id.to_string(),
        started_at: now_rfc3339.to_string(),
        ended_at: Some(now_rfc3339.to_string()),
        origin: block_origin,
        created_at: now_rfc3339.to_string(),
        updated_at: now_rfc3339.to_string(),
        deleted_at: None,
    };

    sessions.create(&new_session).await
}

pub(crate) fn calculate_streak_days(days_with_blocks: &HashSet<i64>, local_day: i64) -> u32 {
    let mut cursor = if days_with_blocks.contains(&local_day) {
        local_day
    } else if days_with_blocks.contains(&(local_day - 1)) {
        local_day - 1
    } else {
        return 0;
    };

    let mut streak: u32 = 0;
    while days_with_blocks.contains(&cursor) {
        streak = streak.saturating_add(1);
        cursor -= 1;
    }
    streak
}

impl CoreServices {
    pub async fn get_daily_block_count(&self) -> Result<u32> {
        let Some(setting) = self.stores.settings.get(SETTING_DAILY_BLOCK_COUNT).await? else {
            return Ok(DEFAULT_DAILY_BLOCK_COUNT);
        };
        match setting.setting_value.trim().parse::<u32>() {
            Ok(v) if (DAILY_BLOCK_COUNT_MIN..=DAILY_BLOCK_COUNT_MAX).contains(&v) => Ok(v),
            _ => Ok(DEFAULT_DAILY_BLOCK_COUNT),
        }
    }

    pub async fn set_daily_block_count(&self, count: u32) -> Result<u32> {
        if !(DAILY_BLOCK_COUNT_MIN..=DAILY_BLOCK_COUNT_MAX).contains(&count) {
            return Err(CoreError::Validation(format!(
                "A quantidade diária de blocos deve estar entre {DAILY_BLOCK_COUNT_MIN} e {DAILY_BLOCK_COUNT_MAX}."
            )));
        }
        self.set_setting(SETTING_DAILY_BLOCK_COUNT, &count.to_string())
            .await?;
        Ok(count)
    }

    pub async fn get_daily_plan(
        &self,
        student_id: &str,
        tz_offset_minutes: i32,
    ) -> Result<DailyPlan> {
        self.require_active_student(student_id).await?;
        let now_unix = self.clock.now_unix_seconds();
        let local_day = local_day_from_unix(now_unix, tz_offset_minutes)?;
        let planned_blocks = self.get_daily_block_count().await?;

        let catalog = levels::track_catalog();
        let track_statuses = self.get_track_status(student_id).await?;
        let unlocked_by_track: HashMap<Track, bool> = track_statuses
            .into_iter()
            .map(|s| (s.track, s.unlocked))
            .collect();

        let stored_progress = self.stores.progress.list_by_student(student_id).await?;
        let mut progress_by_track: HashMap<Track, StudentProgressRecord> =
            HashMap::with_capacity(catalog.len());
        for rec in stored_progress {
            progress_by_track.insert(rec.track, rec);
        }

        // Ordenados do mais recente para o mais antigo (created_at DESC, id DESC).
        let all_blocks = self.stores.blocks.list_all_by_student(student_id).await?;

        let mut completed_blocks: u32 = 0;
        let mut days_with_blocks: HashSet<i64> = HashSet::new();
        let mut last_track_today: Option<Track> = None;
        let mut latest_block_by_track: HashMap<Track, &BlockResultRecord> =
            HashMap::with_capacity(catalog.len());

        for block in &all_blocks {
            let block_day = local_day_from_rfc3339(&block.created_at, tz_offset_minutes)?;
            days_with_blocks.insert(block_day);
            if block_day == local_day {
                completed_blocks = completed_blocks.saturating_add(1);
                if last_track_today.is_none() {
                    last_track_today = Some(block.track);
                }
            }
            latest_block_by_track.entry(block.track).or_insert(block);
        }

        let practiced_today = completed_blocks > 0;
        let session_completed = completed_blocks >= planned_blocks;
        let streak_days = calculate_streak_days(&days_with_blocks, local_day);

        let mut tracks: Vec<DailyPlanTrack> = Vec::with_capacity(catalog.len());
        for info in catalog {
            let track = info.track;
            let progress = progress_by_track.get(&track);
            let has_progress = progress.is_some();
            let current_stage = progress
                .map(|p| p.current_stage_id.clone())
                .unwrap_or_else(|| levels::first_stage(track));
            let last_block = latest_block_by_track.get(&track).copied();
            let track_completed = has_progress
                && current_stage == levels::last_stage(track)
                && last_block
                    .is_some_and(|b| b.stage_id == current_stage && b.outcome == Outcome::Advance);
            let unlocked = unlocked_by_track.get(&track).copied().unwrap_or(false);

            tracks.push(DailyPlanTrack {
                track,
                current_stage,
                has_progress,
                track_completed,
                unlocked,
            });
        }

        // Trilhas elegíveis: liberadas, com progresso registrado e não concluídas.
        let eligible: Vec<&DailyPlanTrack> = tracks
            .iter()
            .filter(|t| t.unlocked && t.has_progress && !t.track_completed)
            .collect();

        let next_track = if eligible.is_empty() {
            None
        } else {
            let mut candidates: Vec<&DailyPlanTrack> = if eligible.len() >= 2 {
                if let Some(last_today) = last_track_today {
                    eligible
                        .iter()
                        .copied()
                        .filter(|t| t.track != last_today)
                        .collect()
                } else {
                    eligible.clone()
                }
            } else {
                eligible.clone()
            };

            if candidates.is_empty() {
                candidates = eligible;
            }

            struct TrackRank<'a> {
                stage_index: u8,
                last_practice: Option<(i64, &'a str)>,
                fixed_order: usize,
                track: Track,
            }

            let mut ranked: Vec<TrackRank<'_>> = Vec::with_capacity(candidates.len());
            for item in candidates {
                let info = levels::stage_info(&item.current_stage)?;
                let last_practice = match latest_block_by_track.get(&item.track).copied() {
                    Some(b) => Some((parse_rfc3339_unix(&b.created_at)?, b.id.as_str())),
                    None => None,
                };
                ranked.push(TrackRank {
                    stage_index: info.index,
                    last_practice,
                    fixed_order: track_fixed_order(item.track),
                    track: item.track,
                });
            }

            // 1) menor índice de etapa
            // 2) prática mais antiga (None = nunca praticada vem primeiro)
            // 3) ordem fixa addition, subtraction, multiplication, division
            ranked.sort_by(|a, b| {
                a.stage_index
                    .cmp(&b.stage_index)
                    .then_with(|| a.last_practice.cmp(&b.last_practice))
                    .then_with(|| a.fixed_order.cmp(&b.fixed_order))
            });
            ranked.first().map(|entry| entry.track)
        };

        Ok(DailyPlan {
            local_day,
            planned_blocks,
            completed_blocks,
            session_completed,
            next_track,
            streak_days,
            practiced_today,
            tracks,
        })
    }
}
