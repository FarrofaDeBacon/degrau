use crate::domain::{
    BlockDetailAttempt, BlockHistoryItem, BlockHistoryPage, BlockOrigin, BlockResultRecord,
    CommonErrorsReport, DailyActivityDay, ErrorTagStat, MissedPromptStat, PanelStudent,
    StreakSummary, StudentOverviewReport, StudentProgressRecord, TrackOverviewItem,
};
use crate::engine::Track;
use crate::error::{CoreError, Result};
use crate::levels;
use crate::progress::Outcome;
use crate::services::clock::{
    format_utc_rfc3339, local_day_from_rfc3339, local_day_from_unix, validate_tz_offset,
};
use crate::services::daily::calculate_streak_days;
use crate::services::CoreServices;
use crate::store::ReportStore;
use std::collections::{BTreeSet, HashMap, HashSet};

pub const ALLOWED_REPORT_RANGES: [u32; 3] = [7, 30, 90];
pub const MAX_BLOCK_HISTORY_LIMIT: u32 = 50;
pub const MAX_TOP_ERROR_TAGS: usize = 5;
pub const MAX_TOP_MISSED_PROMPTS: usize = 10;
pub const OTHER_ERROR_TAG: &str = "other";

const SECONDS_PER_DAY: i64 = 86_400;
const UTC_PREFILTER_MARGIN_SECONDS: i64 = 120;

fn validate_range_days(range_days: u32) -> Result<()> {
    if !ALLOWED_REPORT_RANGES.contains(&range_days) {
        return Err(CoreError::Validation(
            "O período do relatório deve ser 7, 30 ou 90 dias.".to_string(),
        ));
    }
    Ok(())
}

fn utc_window_for_local_days(
    start_day: i64,
    end_day: i64,
    tz_offset_minutes: i32,
) -> (String, String) {
    let tz_secs = i64::from(tz_offset_minutes) * 60;
    let start_unix = start_day
        .saturating_mul(SECONDS_PER_DAY)
        .saturating_sub(tz_secs)
        .saturating_sub(UTC_PREFILTER_MARGIN_SECONDS);
    let end_unix = (end_day.saturating_add(1))
        .saturating_mul(SECONDS_PER_DAY)
        .saturating_sub(tz_secs)
        .saturating_add(UTC_PREFILTER_MARGIN_SECONDS);
    (format_utc_rfc3339(start_unix), format_utc_rfc3339(end_unix))
}

fn calculate_longest_streak_days(days_with_blocks: &HashSet<i64>) -> u32 {
    if days_with_blocks.is_empty() {
        return 0;
    }
    let sorted: BTreeSet<i64> = days_with_blocks.iter().copied().collect();
    let mut best: u32 = 0;
    let mut current: u32 = 0;
    let mut prev: Option<i64> = None;

    for day in sorted {
        if let Some(p) = prev {
            if day == p + 1 {
                current = current.saturating_add(1);
            } else {
                current = 1;
            }
        } else {
            current = 1;
        }
        if current > best {
            best = current;
        }
        prev = Some(day);
    }

    best
}

fn floor_percent(numerator: u64, denominator: u64) -> u32 {
    if denominator == 0 {
        return 0;
    }
    let pct = numerator.saturating_mul(100) / denominator;
    u32::try_from(pct.min(100)).unwrap_or(100)
}

impl CoreServices {
    fn report_store(&self) -> Result<&dyn ReportStore> {
        self.stores.reports.as_deref().ok_or_else(|| {
            CoreError::Internal("Serviço de relatórios não está disponível neste ambiente.".into())
        })
    }

    async fn require_panel_student(&self, student_id: &str) -> Result<PanelStudent> {
        let trimmed = student_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do aluno é obrigatório.".to_string(),
            ));
        }
        let report_store = self.report_store()?;
        report_store
            .find_student_including_archived(trimmed)
            .await?
            .ok_or_else(|| CoreError::NotFound("Aluno não encontrado.".to_string()))
    }

    pub async fn list_panel_students(&self, token: &str) -> Result<Vec<PanelStudent>> {
        self.validate_and_touch_panel_token(token)?;
        let report_store = self.report_store()?;
        report_store.list_all_students_including_archived().await
    }

    pub async fn get_student_overview(
        &self,
        token: &str,
        student_id: &str,
        range_days: u32,
        tz_offset_minutes: i32,
    ) -> Result<StudentOverviewReport> {
        self.validate_and_touch_panel_token(token)?;
        validate_range_days(range_days)?;
        validate_tz_offset(tz_offset_minutes)?;
        let student = self.require_panel_student(student_id).await?;

        let today = local_day_from_unix(self.clock.now_unix_seconds(), tz_offset_minutes)?;
        let start_day = today - i64::from(range_days) + 1;

        let progress_list = self.stores.progress.list_by_student(&student.id).await?;
        let mut progress_by_track: HashMap<Track, StudentProgressRecord> =
            HashMap::with_capacity(4);
        for rec in progress_list {
            progress_by_track.insert(rec.track, rec);
        }

        // Blocos do aluno ordenados do mais recente para o mais antigo (created_at DESC, id DESC).
        let all_blocks = self.stores.blocks.list_all_by_student(&student.id).await?;

        #[derive(Default)]
        struct TrackAgg {
            blocks_in_range: u64,
            sum_correct: u64,
            sum_questions: u64,
            advance_count: u64,
            repeat_count: u64,
            regress_count: u64,
            last_activity_day: Option<i64>,
            latest_block: Option<BlockResultRecord>,
        }

        let mut agg: HashMap<Track, TrackAgg> = HashMap::with_capacity(4);
        for block in all_blocks {
            let block_day = local_day_from_rfc3339(&block.created_at, tz_offset_minutes)?;
            let entry = agg.entry(block.track).or_default();
            if entry.latest_block.is_none() {
                entry.latest_block = Some(block.clone());
            }
            entry.last_activity_day = Some(
                entry
                    .last_activity_day
                    .map_or(block_day, |cur| cur.max(block_day)),
            );

            if block_day >= start_day && block_day <= today {
                entry.blocks_in_range = entry.blocks_in_range.saturating_add(1);
                entry.sum_correct = entry
                    .sum_correct
                    .saturating_add(u64::from(block.correct_count));
                entry.sum_questions = entry
                    .sum_questions
                    .saturating_add(u64::from(block.question_count));
                match block.outcome {
                    Outcome::Advance => {
                        entry.advance_count = entry.advance_count.saturating_add(1);
                    }
                    Outcome::Repeat => {
                        entry.repeat_count = entry.repeat_count.saturating_add(1);
                    }
                    Outcome::Regress => {
                        entry.regress_count = entry.regress_count.saturating_add(1);
                    }
                }
            }
        }

        let catalog = levels::track_catalog();
        let mut latest_placements = self.latest_graded_placement_by_track(&student.id).await?;
        let mut tracks = Vec::with_capacity(catalog.len());
        for info in catalog {
            let track = info.track;
            let progress = progress_by_track.get(&track);
            let has_progress = progress.is_some();
            let current_stage = progress
                .map(|p| p.current_stage_id.clone())
                .unwrap_or_else(|| levels::first_stage(track));
            let stage_index = u32::from(current_stage.number);
            let total_stages = u32::from(track.stage_count());

            let track_agg = agg.remove(&track).unwrap_or_default();
            let track_completed = has_progress
                && current_stage == levels::last_stage(track)
                && track_agg
                    .latest_block
                    .as_ref()
                    .is_some_and(|b| b.stage_id == current_stage && b.outcome == Outcome::Advance);

            let accuracy_percent = if track_agg.blocks_in_range == 0 {
                None
            } else {
                Some(floor_percent(
                    track_agg.sum_correct,
                    track_agg.sum_questions,
                ))
            };
            let latest_placement = latest_placements.remove(&track);

            tracks.push(TrackOverviewItem {
                track,
                current_stage,
                stage_index,
                total_stages,
                track_completed,
                blocks_in_range: track_agg.blocks_in_range,
                accuracy_percent,
                advance_count: track_agg.advance_count,
                repeat_count: track_agg.repeat_count,
                regress_count: track_agg.regress_count,
                last_activity_day: track_agg.last_activity_day,
                latest_placement,
            });
        }

        Ok(StudentOverviewReport {
            student_id: student.id,
            range_days,
            tracks,
        })
    }

    pub async fn get_daily_activity(
        &self,
        token: &str,
        student_id: &str,
        range_days: u32,
        tz_offset_minutes: i32,
    ) -> Result<Vec<DailyActivityDay>> {
        self.validate_and_touch_panel_token(token)?;
        validate_range_days(range_days)?;
        validate_tz_offset(tz_offset_minutes)?;
        let student = self.require_panel_student(student_id).await?;

        let today = local_day_from_unix(self.clock.now_unix_seconds(), tz_offset_minutes)?;
        let start_day = today - i64::from(range_days) + 1;
        let (start_utc, end_utc) = utc_window_for_local_days(start_day, today, tz_offset_minutes);

        let report_store = self.report_store()?;
        let blocks = report_store
            .list_blocks_in_utc_window(&student.id, &start_utc, &end_utc)
            .await?;

        let mut days: Vec<DailyActivityDay> = (0..i64::from(range_days))
            .map(|offset| DailyActivityDay {
                local_day: start_day + offset,
                blocks_count: 0,
                questions_count: 0,
                correct_count: 0,
                total_seconds: 0,
                screen_blocks: 0,
                paper_blocks: 0,
            })
            .collect();

        for block in blocks {
            let block_day = local_day_from_rfc3339(&block.created_at, tz_offset_minutes)?;
            if block_day < start_day || block_day > today {
                continue;
            }
            let Ok(idx) = usize::try_from(block_day - start_day) else {
                continue;
            };
            if let Some(day) = days.get_mut(idx) {
                day.blocks_count = day.blocks_count.saturating_add(1);
                day.questions_count = day
                    .questions_count
                    .saturating_add(u64::from(block.question_count));
                day.correct_count = day
                    .correct_count
                    .saturating_add(u64::from(block.correct_count));
                day.total_seconds = day
                    .total_seconds
                    .saturating_add(u64::from(block.total_seconds));
                match block.origin {
                    BlockOrigin::Screen => {
                        day.screen_blocks = day.screen_blocks.saturating_add(1);
                    }
                    BlockOrigin::Paper => {
                        day.paper_blocks = day.paper_blocks.saturating_add(1);
                    }
                }
            }
        }

        Ok(days)
    }

    pub async fn get_streaks(
        &self,
        token: &str,
        student_id: &str,
        tz_offset_minutes: i32,
    ) -> Result<StreakSummary> {
        self.validate_and_touch_panel_token(token)?;
        validate_tz_offset(tz_offset_minutes)?;
        let student = self.require_panel_student(student_id).await?;

        let today = local_day_from_unix(self.clock.now_unix_seconds(), tz_offset_minutes)?;
        let all_blocks = self.stores.blocks.list_all_by_student(&student.id).await?;

        let mut days_with_blocks: HashSet<i64> = HashSet::new();
        for block in &all_blocks {
            let day = local_day_from_rfc3339(&block.created_at, tz_offset_minutes)?;
            days_with_blocks.insert(day);
        }

        Ok(StreakSummary {
            current_streak_days: calculate_streak_days(&days_with_blocks, today),
            longest_streak_days: calculate_longest_streak_days(&days_with_blocks),
        })
    }

    pub async fn get_common_errors(
        &self,
        token: &str,
        student_id: &str,
        range_days: u32,
        tz_offset_minutes: i32,
    ) -> Result<CommonErrorsReport> {
        self.validate_and_touch_panel_token(token)?;
        validate_range_days(range_days)?;
        validate_tz_offset(tz_offset_minutes)?;
        let student = self.require_panel_student(student_id).await?;

        let today = local_day_from_unix(self.clock.now_unix_seconds(), tz_offset_minutes)?;
        let start_day = today - i64::from(range_days) + 1;
        let (start_utc, end_utc) = utc_window_for_local_days(start_day, today, tz_offset_minutes);

        let report_store = self.report_store()?;
        let rows = report_store
            .list_attempts_in_utc_window(&student.id, &start_utc, &end_utc)
            .await?;

        let mut total_errors: u64 = 0;
        let mut tag_counts: HashMap<String, u64> = HashMap::new();
        let mut prompt_counts: HashMap<String, (u64, u64)> = HashMap::new();

        for row in rows {
            let block_day = local_day_from_rfc3339(&row.block_created_at, tz_offset_minutes)?;
            if block_day < start_day || block_day > today {
                continue;
            }

            let entry = prompt_counts.entry(row.prompt).or_insert((0, 0));
            entry.1 = entry.1.saturating_add(1);

            if !row.is_correct {
                total_errors = total_errors.saturating_add(1);
                entry.0 = entry.0.saturating_add(1);

                let mut had_tag = false;
                if let Some(raw_tags) = row.error_tag.as_deref() {
                    for part in raw_tags.split(',') {
                        let cleaned = part.trim();
                        if !cleaned.is_empty() {
                            had_tag = true;
                            *tag_counts.entry(cleaned.to_string()).or_insert(0) += 1;
                        }
                    }
                }
                if !had_tag {
                    *tag_counts.entry(OTHER_ERROR_TAG.to_string()).or_insert(0) += 1;
                }
            }
        }

        let mut sorted_tags: Vec<(String, u64)> = tag_counts.into_iter().collect();
        sorted_tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let top_tags: Vec<ErrorTagStat> = sorted_tags
            .into_iter()
            .take(MAX_TOP_ERROR_TAGS)
            .map(|(tag, count)| ErrorTagStat {
                tag,
                count,
                percent_of_errors: floor_percent(count, total_errors),
            })
            .collect();

        let mut missed: Vec<MissedPromptStat> = prompt_counts
            .into_iter()
            .filter_map(|(prompt, (wrong_count, total_count))| {
                if total_count >= 2 && wrong_count >= 1 {
                    Some(MissedPromptStat {
                        prompt,
                        wrong_count,
                        total_count,
                    })
                } else {
                    None
                }
            })
            .collect();

        missed.sort_by(|a, b| {
            b.wrong_count
                .cmp(&a.wrong_count)
                .then_with(|| {
                    let lhs = u128::from(b.wrong_count) * u128::from(a.total_count);
                    let rhs = u128::from(a.wrong_count) * u128::from(b.total_count);
                    lhs.cmp(&rhs)
                })
                .then_with(|| a.prompt.cmp(&b.prompt))
        });
        missed.truncate(MAX_TOP_MISSED_PROMPTS);

        Ok(CommonErrorsReport {
            total_errors,
            top_tags,
            top_missed_prompts: missed,
        })
    }

    pub async fn get_block_history(
        &self,
        token: &str,
        student_id: &str,
        limit: u32,
        offset: u64,
        tz_offset_minutes: i32,
    ) -> Result<BlockHistoryPage> {
        self.validate_and_touch_panel_token(token)?;
        validate_tz_offset(tz_offset_minutes)?;
        if limit == 0 || limit > MAX_BLOCK_HISTORY_LIMIT {
            return Err(CoreError::Validation(format!(
                "O limite do histórico deve estar entre 1 e {MAX_BLOCK_HISTORY_LIMIT}."
            )));
        }
        let student = self.require_panel_student(student_id).await?;

        let report_store = self.report_store()?;
        let total = report_store.count_blocks_by_student(&student.id).await?;
        let rows = report_store
            .list_block_history_page(&student.id, limit, offset)
            .await?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let b = row.block;
            let local_day = local_day_from_rfc3339(&b.created_at, tz_offset_minutes)?;
            let accuracy_percent =
                floor_percent(u64::from(b.correct_count), u64::from(b.question_count));
            let avg_millis_per_question = if b.question_count > 0 {
                u64::from(b.total_seconds).saturating_mul(1000) / u64::from(b.question_count)
            } else {
                0
            };
            items.push(BlockHistoryItem {
                block_result_id: b.id,
                local_day,
                track: b.track,
                stage_id: b.stage_id,
                origin: b.origin,
                accuracy_percent,
                avg_millis_per_question,
                outcome: b.outcome,
                short_code: row.short_code,
            });
        }

        Ok(BlockHistoryPage { total, items })
    }

    pub async fn get_block_detail(
        &self,
        token: &str,
        block_result_id: &str,
    ) -> Result<Vec<BlockDetailAttempt>> {
        self.validate_and_touch_panel_token(token)?;
        let trimmed = block_result_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do bloco é obrigatório.".to_string(),
            ));
        }

        let report_store = self.report_store()?;
        let block = report_store
            .find_block_by_id(trimmed)
            .await?
            .ok_or_else(|| CoreError::NotFound("Bloco não encontrado.".to_string()))?;

        // Garante que o bloco pertence a um aluno existente (ativo ou arquivado).
        let _student = self.require_panel_student(&block.student_id).await?;

        let attempts = self.stores.blocks.list_attempts(&block.id).await?;
        Ok(attempts
            .into_iter()
            .map(|a| BlockDetailAttempt {
                position: a.position,
                prompt: a.prompt,
                expected_display: a.expected_answer,
                given_answer: a.given_answer,
                is_correct: a.is_correct,
                elapsed_ms: a.elapsed_ms,
            })
            .collect())
    }
}
