use crate::domain::{
    AnswerKey, AnswerKeyItem, AttemptRecord, BlockOrigin, BlockResultRecord, CreateAuditLogInput,
    GradeSubmission, GradedWorksheetResult, PrintableQuestion, PrintableWorksheet, SessionOrigin,
    SnapshotAnswer, StudentProgressRecord, WorksheetKind, WorksheetRecord, WorksheetReviewItem,
    WorksheetSnapshot, WorksheetSnapshotItem, WorksheetStatus, WorksheetSummary,
};
use crate::engine::prng::SplitMix64;
use crate::engine::{
    check_answer_detailed, generate_block, AnswerVerdict, IncorrectReason, Question, StageId,
    Track, ENGINE_VERSION,
};
use crate::error::{CoreError, Result};
use crate::levels::{self, PrintStyle};
use crate::print::print_parts;
use crate::progress::{
    evaluate_block_with_pace, evaluate_fixed_placement, BlockInput, PlacementResult, ProgressState,
    StageSample, FIXED_QUESTIONS_PER_STAGE,
};
use crate::services::clock::{format_utc_rfc3339, validate_tz_offset};
use crate::services::daily::get_or_create_daily_session;
use crate::services::CoreServices;
use crate::store::{run_in_tx, TransactionPolicy};
use std::collections::HashSet;
use uuid::Uuid;

pub const WORKSHEET_MIN_BATCH_COUNT: u32 = 1;
pub const WORKSHEET_MAX_BATCH_COUNT: u32 = 5;
pub const WORKSHEET_PRACTICE_QUESTION_COUNT: usize = 20;
pub const WORKSHEET_MIN_TOTAL_SECONDS: u32 = 1;
pub const WORKSHEET_MAX_TOTAL_SECONDS: u32 = 7_200;
const PLACEMENT_DEDUP_MAX_ATTEMPTS: u64 = 16;
const PLACEMENT_DEDUP_SEED_STEP: u64 = 0x9E37_79B9_7F4A_7C15;

pub fn format_short_code(number: u64) -> String {
    format!("F-{number:04}")
}

/// Calcula o tempo-alvo total da folha em segundos inteiros:
/// `scaled_goal_seconds(stage, tightened, pace_percent) * question_count`.
pub fn compute_worksheet_target_seconds(
    stage: &StageId,
    tightened: bool,
    pace_percent: u32,
    question_count: u32,
) -> Result<u32> {
    let per_question = levels::scaled_goal_seconds(stage, tightened, pace_percent)?;
    let total = u64::from(per_question) * u64::from(question_count);
    u32::try_from(total)
        .map_err(|_| CoreError::Internal("Overflow ao calcular tempo-alvo da folha.".to_string()))
}

/// Converte o tempo-alvo em segundos para minutos inteiros arredondados para cima (`ceil(s / 60)`).
pub const fn target_minutes_from_seconds(target_seconds: u32) -> u32 {
    target_seconds.div_ceil(60)
}

fn parse_snapshot(items_json: &str) -> Result<WorksheetSnapshot> {
    serde_json::from_str(items_json)
        .map_err(|_| CoreError::Database("Snapshot items_json da folha está inválido.".to_string()))
}

fn snapshot_item_to_question(item: &WorksheetSnapshotItem) -> Question {
    Question {
        stage_id: item.stage_id.clone(),
        prompt: item.prompt.clone(),
        answer: item.answer.to_engine_answer(),
        error_tags: item.error_tags.clone(),
        layout: item.layout,
    }
}

enum EvaluatedSubmissionItem {
    Answer {
        given_trimmed: String,
        is_correct: bool,
        reason: Option<IncorrectReason>,
    },
    Mark {
        is_correct: bool,
    },
}

fn format_worksheet_error_tags(
    base_tags: &[String],
    reason: Option<IncorrectReason>,
) -> Option<String> {
    let mut tags: Vec<&str> = base_tags.iter().map(String::as_str).collect();
    if reason == Some(IncorrectReason::NotSimplified) && !tags.contains(&"not_simplified") {
        tags.push("not_simplified");
    }
    if tags.is_empty() {
        None
    } else {
        Some(tags.join(","))
    }
}

fn evaluate_submission_against_snapshot(
    snapshot: &WorksheetSnapshot,
    expected_count: usize,
    submission: &GradeSubmission,
) -> Result<Vec<EvaluatedSubmissionItem>> {
    if snapshot.items.len() != expected_count {
        return Err(CoreError::Database(format!(
            "Snapshot inconsistente: esperava {expected_count} questões, encontrou {}.",
            snapshot.items.len()
        )));
    }

    match submission {
        GradeSubmission::Answers { answers } => {
            if answers.len() != expected_count {
                return Err(CoreError::Validation(format!(
                    "A correção exige exatamente {expected_count} respostas, mas recebeu {}.",
                    answers.len()
                )));
            }
            let mut by_pos: Vec<Option<&str>> = vec![None; expected_count];
            for item in answers {
                if item.position == 0 || (item.position as usize) > expected_count {
                    return Err(CoreError::Validation(format!(
                        "Posição de questão fora do intervalo 1..={expected_count}: {}.",
                        item.position
                    )));
                }
                let slot = (item.position - 1) as usize;
                if by_pos[slot].is_some() {
                    return Err(CoreError::Validation(format!(
                        "Posição duplicada na correção: {}.",
                        item.position
                    )));
                }
                by_pos[slot] = Some(item.given_answer.as_str());
            }

            let mut out = Vec::with_capacity(expected_count);
            for (idx, snap_item) in snapshot.items.iter().enumerate() {
                let raw_given = by_pos[idx].ok_or_else(|| {
                    CoreError::Validation(format!("Resposta ausente para a posição {}.", idx + 1))
                })?;
                let question = snapshot_item_to_question(snap_item);
                let verdict = check_answer_detailed(&question, raw_given);
                let (is_correct, reason) = match verdict {
                    AnswerVerdict::Correct => (true, None),
                    AnswerVerdict::Incorrect(r) => (false, Some(r)),
                };
                out.push(EvaluatedSubmissionItem::Answer {
                    given_trimmed: raw_given.trim().to_string(),
                    is_correct,
                    reason,
                });
            }
            Ok(out)
        }
        GradeSubmission::Marks { marks } => {
            if marks.len() != expected_count {
                return Err(CoreError::Validation(format!(
                    "A correção exige exatamente {expected_count} marcações, mas recebeu {}.",
                    marks.len()
                )));
            }
            let mut by_pos: Vec<Option<bool>> = vec![None; expected_count];
            for item in marks {
                if item.position == 0 || (item.position as usize) > expected_count {
                    return Err(CoreError::Validation(format!(
                        "Posição de questão fora do intervalo 1..={expected_count}: {}.",
                        item.position
                    )));
                }
                let slot = (item.position - 1) as usize;
                if by_pos[slot].is_some() {
                    return Err(CoreError::Validation(format!(
                        "Posição duplicada na correção: {}.",
                        item.position
                    )));
                }
                by_pos[slot] = Some(item.correct);
            }

            let mut out = Vec::with_capacity(expected_count);
            for (idx, maybe_correct) in by_pos.into_iter().enumerate() {
                let is_correct = maybe_correct.ok_or_else(|| {
                    CoreError::Validation(format!("Marcação ausente para a posição {}.", idx + 1))
                })?;
                out.push(EvaluatedSubmissionItem::Mark { is_correct });
            }
            Ok(out)
        }
    }
}

impl CoreServices {
    async fn require_active_student_for_worksheet(
        &self,
        student_id: &str,
    ) -> Result<crate::domain::Student> {
        let trimmed = student_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do aluno é obrigatório.".to_string(),
            ));
        }
        let student = self
            .stores
            .students
            .find_by_id(trimmed)
            .await?
            .ok_or_else(|| CoreError::Validation("Aluno inexistente ou arquivado.".to_string()))?;

        if !student.active || student.deleted_at.is_some() {
            return Err(CoreError::Validation(
                "O aluno informado está arquivado ou inativo.".to_string(),
            ));
        }
        Ok(student)
    }

    /// Gera de 1 a 5 folhas de treino de 20 questões (com snapshot completo em `items_json`) em UMA transação.
    pub async fn create_worksheets(
        &self,
        student_id: &str,
        track: Track,
        stage_id: Option<StageId>,
        count: u32,
    ) -> Result<Vec<WorksheetSummary>> {
        if !(WORKSHEET_MIN_BATCH_COUNT..=WORKSHEET_MAX_BATCH_COUNT).contains(&count) {
            return Err(CoreError::Validation(format!(
                "A quantidade de folhas deve estar entre {WORKSHEET_MIN_BATCH_COUNT} e {WORKSHEET_MAX_BATCH_COUNT}."
            )));
        }
        let student = self
            .require_active_student_for_worksheet(student_id)
            .await?;
        self.require_track_unlocked(&student.id, track).await?;

        let progress_rec = self
            .stores
            .progress
            .get_by_student_and_track(&student.id, track)
            .await?;

        let target_stage = match stage_id {
            Some(stage) => {
                stage.validate()?;
                if stage.track != track {
                    return Err(CoreError::Validation(format!(
                        "A etapa '{}' não pertence à trilha '{}'.",
                        stage, track
                    )));
                }
                stage
            }
            None => match &progress_rec {
                Some(rec) => rec.current_stage_id.clone(),
                None => levels::first_stage(track),
            },
        };

        let time_goal_tightened = progress_rec.as_ref().is_some_and(|r| r.time_goal_tightened);
        let pace_percent = self.get_student_pace_internal(&student.id).await?;
        let target_seconds = compute_worksheet_target_seconds(
            &target_stage,
            time_goal_tightened,
            pace_percent,
            WORKSHEET_PRACTICE_QUESTION_COUNT as u32,
        )?;

        let now = format_utc_rfc3339(self.clock.now_unix_seconds());
        let mut prepared: Vec<(u64, String)> = Vec::with_capacity(count as usize);

        for _ in 0..count {
            let seed = self.seed_source.next_seed();
            let questions = generate_block(&target_stage, seed, WORKSHEET_PRACTICE_QUESTION_COUNT)?;
            let items: Vec<WorksheetSnapshotItem> = questions
                .into_iter()
                .enumerate()
                .map(|(idx, q)| WorksheetSnapshotItem {
                    position: (idx + 1) as u32,
                    stage_id: q.stage_id,
                    prompt: q.prompt,
                    answer: SnapshotAnswer::from_engine_answer(&q.answer),
                    error_tags: q.error_tags,
                    layout: q.layout,
                })
                .collect();
            let snapshot = WorksheetSnapshot {
                engine_version: ENGINE_VERSION,
                stage_id: Some(target_stage.clone()),
                target_seconds: Some(target_seconds),
                items,
            };
            let items_json = serde_json::to_string(&snapshot)
                .map_err(|e| CoreError::Database(format!("Falha ao serializar snapshot: {e}")))?;
            prepared.push((seed, items_json));
        }

        if let Some(tx_manager) = &self.stores.tx_manager {
            let sid = student.id.clone();
            let stg = target_stage.clone();
            let ts = now.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let sid = sid.clone();
                    let stg = stg.clone();
                    let ts = ts.clone();
                    let prepared = prepared.clone();
                    Box::pin(async move {
                        let mut next_num = tx.worksheets().next_short_number().await?;
                        let mut summaries = Vec::with_capacity(prepared.len());

                        for (seed, items_json) in prepared {
                            let short_code = format_short_code(next_num);
                            next_num = next_num.saturating_add(1);
                            let record = WorksheetRecord {
                                id: Uuid::now_v7().to_string(),
                                short_code,
                                student_id: sid.clone(),
                                track,
                                stage_id: Some(stg.clone()),
                                kind: WorksheetKind::Practice,
                                question_count: WORKSHEET_PRACTICE_QUESTION_COUNT as u32,
                                seed: seed.to_string(),
                                engine_version: ENGINE_VERSION,
                                items_json,
                                status: WorksheetStatus::Pending,
                                printed_count: 0,
                                graded_at: None,
                                total_seconds: None,
                                created_at: ts.clone(),
                                updated_at: ts.clone(),
                                deleted_at: None,
                            };
                            let saved = tx.worksheets().insert(&record).await?;
                            tx.audit()
                                .record(&CreateAuditLogInput {
                                    action: "worksheet.created".to_string(),
                                    entity: "worksheet".to_string(),
                                    entity_id: Some(saved.id.clone()),
                                })
                                .await?;
                            summaries.push(saved.to_summary());
                        }
                        Ok(summaries)
                    })
                },
            )
            .await
        } else {
            let mut next_num = self.stores.worksheets.next_short_number().await?;
            let mut summaries = Vec::with_capacity(prepared.len());
            for (seed, items_json) in prepared {
                let short_code = format_short_code(next_num);
                next_num = next_num.saturating_add(1);
                let record = WorksheetRecord {
                    id: Uuid::now_v7().to_string(),
                    short_code,
                    student_id: student.id.clone(),
                    track,
                    stage_id: Some(target_stage.clone()),
                    kind: WorksheetKind::Practice,
                    question_count: WORKSHEET_PRACTICE_QUESTION_COUNT as u32,
                    seed: seed.to_string(),
                    engine_version: ENGINE_VERSION,
                    items_json,
                    status: WorksheetStatus::Pending,
                    printed_count: 0,
                    graded_at: None,
                    total_seconds: None,
                    created_at: now.clone(),
                    updated_at: now.clone(),
                    deleted_at: None,
                };
                let saved = self.stores.worksheets.insert(&record).await?;
                self.stores
                    .audit
                    .record(&CreateAuditLogInput {
                        action: "worksheet.created".to_string(),
                        entity: "worksheet".to_string(),
                        entity_id: Some(saved.id.clone()),
                    })
                    .await?;
                summaries.push(saved.to_summary());
            }
            Ok(summaries)
        }
    }

    /// Gera uma folha de nivelamento fixa para uma trilha (4 questões por etapa, da 01 à última).
    pub async fn create_placement_worksheet(
        &self,
        student_id: &str,
        track: Track,
    ) -> Result<WorksheetSummary> {
        let student = self
            .require_active_student_for_worksheet(student_id)
            .await?;
        self.require_track_unlocked(&student.id, track).await?;
        let base_seed = self.seed_source.next_seed();
        let mut rng = SplitMix64::new(base_seed);

        let stage_count = track.stage_count();
        let total_questions = u32::from(stage_count) * FIXED_QUESTIONS_PER_STAGE;
        let mut items: Vec<WorksheetSnapshotItem> = Vec::with_capacity(total_questions as usize);
        let mut seen_prompts: HashSet<String> = HashSet::with_capacity(total_questions as usize);
        let mut position: u32 = 1;
        let needed = FIXED_QUESTIONS_PER_STAGE as usize;

        for num in 1..=stage_count {
            let stage = StageId::new(track, num)?;
            let stage_seed = rng.next_u64();
            let mut chosen: Vec<Question> = Vec::with_capacity(needed);
            let mut stage_prompts: HashSet<String> = HashSet::with_capacity(needed);
            let mut first_block: Vec<Question> = Vec::new();

            for attempt in 0..PLACEMENT_DEDUP_MAX_ATTEMPTS {
                let attempt_seed =
                    stage_seed.wrapping_add(attempt.wrapping_mul(PLACEMENT_DEDUP_SEED_STEP));
                let candidate_block =
                    generate_block(&stage, attempt_seed, WORKSHEET_PRACTICE_QUESTION_COUNT)?;
                if attempt == 0 {
                    first_block = candidate_block.clone();
                }
                for q in candidate_block {
                    if chosen.len() >= needed {
                        break;
                    }
                    if !seen_prompts.contains(&q.prompt) && !stage_prompts.contains(&q.prompt) {
                        stage_prompts.insert(q.prompt.clone());
                        chosen.push(q);
                    }
                }
                if chosen.len() >= needed {
                    break;
                }
            }

            if chosen.len() < needed {
                for q in first_block {
                    if chosen.len() >= needed {
                        break;
                    }
                    if !stage_prompts.contains(&q.prompt) {
                        stage_prompts.insert(q.prompt.clone());
                        chosen.push(q);
                    }
                }
            }

            for q in chosen {
                seen_prompts.insert(q.prompt.clone());
                items.push(WorksheetSnapshotItem {
                    position,
                    stage_id: q.stage_id,
                    prompt: q.prompt,
                    answer: SnapshotAnswer::from_engine_answer(&q.answer),
                    error_tags: q.error_tags,
                    layout: q.layout,
                });
                position = position.saturating_add(1);
            }
        }

        let snapshot = WorksheetSnapshot {
            engine_version: ENGINE_VERSION,
            stage_id: None,
            target_seconds: None,
            items,
        };
        let items_json = serde_json::to_string(&snapshot)
            .map_err(|e| CoreError::Database(format!("Falha ao serializar snapshot: {e}")))?;
        let now = format_utc_rfc3339(self.clock.now_unix_seconds());

        if let Some(tx_manager) = &self.stores.tx_manager {
            let sid = student.id.clone();
            let ts = now.clone();
            let json = items_json.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let sid = sid.clone();
                    let ts = ts.clone();
                    let json = json.clone();
                    Box::pin(async move {
                        let next_num = tx.worksheets().next_short_number().await?;
                        let record = WorksheetRecord {
                            id: Uuid::now_v7().to_string(),
                            short_code: format_short_code(next_num),
                            student_id: sid,
                            track,
                            stage_id: None,
                            kind: WorksheetKind::Placement,
                            question_count: total_questions,
                            seed: base_seed.to_string(),
                            engine_version: ENGINE_VERSION,
                            items_json: json,
                            status: WorksheetStatus::Pending,
                            printed_count: 0,
                            graded_at: None,
                            total_seconds: None,
                            created_at: ts.clone(),
                            updated_at: ts,
                            deleted_at: None,
                        };
                        let saved = tx.worksheets().insert(&record).await?;
                        tx.audit()
                            .record(&CreateAuditLogInput {
                                action: "worksheet.placement_created".to_string(),
                                entity: "worksheet".to_string(),
                                entity_id: Some(saved.id.clone()),
                            })
                            .await?;
                        Ok(saved.to_summary())
                    })
                },
            )
            .await
        } else {
            let next_num = self.stores.worksheets.next_short_number().await?;
            let record = WorksheetRecord {
                id: Uuid::now_v7().to_string(),
                short_code: format_short_code(next_num),
                student_id: student.id,
                track,
                stage_id: None,
                kind: WorksheetKind::Placement,
                question_count: total_questions,
                seed: base_seed.to_string(),
                engine_version: ENGINE_VERSION,
                items_json,
                status: WorksheetStatus::Pending,
                printed_count: 0,
                graded_at: None,
                total_seconds: None,
                created_at: now.clone(),
                updated_at: now,
                deleted_at: None,
            };
            let saved = self.stores.worksheets.insert(&record).await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "worksheet.placement_created".to_string(),
                    entity: "worksheet".to_string(),
                    entity_id: Some(saved.id.clone()),
                })
                .await?;
            Ok(saved.to_summary())
        }
    }

    pub async fn list_worksheets(
        &self,
        student_id: &str,
        status: Option<WorksheetStatus>,
    ) -> Result<Vec<WorksheetSummary>> {
        let student = self
            .require_active_student_for_worksheet(student_id)
            .await?;
        let records = self
            .stores
            .worksheets
            .list_by_student(&student.id, status)
            .await?;
        Ok(records.into_iter().map(|r| r.to_summary()).collect())
    }

    /// Retorna a folha para impressão do aluno a partir do snapshot gravado.
    /// Nunca expõe respostas, `expected_display`, `error_tags` nem `stage_id` por questão.
    pub async fn get_worksheet_for_print(&self, worksheet_id: &str) -> Result<PrintableWorksheet> {
        let trimmed = worksheet_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador da folha é obrigatório.".to_string(),
            ));
        }

        let ws = self
            .stores
            .worksheets
            .find_by_id(trimmed)
            .await?
            .ok_or_else(|| CoreError::NotFound("Folha não encontrada.".to_string()))?;

        let student = self
            .stores
            .students
            .find_by_id(&ws.student_id)
            .await?
            .ok_or_else(|| CoreError::NotFound("Aluno da folha não encontrado.".to_string()))?;

        let snapshot = parse_snapshot(&ws.items_json)?;
        let target_minutes = if ws.kind == WorksheetKind::Practice {
            snapshot.target_seconds.map(target_minutes_from_seconds)
        } else {
            None
        };
        let print_style = match (&ws.kind, &ws.stage_id) {
            (WorksheetKind::Practice, Some(stage)) => levels::stage_print_style(stage),
            _ => PrintStyle::Horizontal,
        };
        let questions_per_page = match (&ws.kind, &ws.stage_id) {
            (WorksheetKind::Practice, Some(stage)) => levels::stage_questions_per_page(stage),
            _ => levels::DEFAULT_QUESTIONS_PER_PAGE,
        };
        let questions = snapshot
            .items
            .into_iter()
            .map(|item| {
                let parts = if ws.kind == WorksheetKind::Practice
                    && print_style != PrintStyle::Horizontal
                {
                    print_parts(&item.stage_id.to_string(), &item.prompt)
                } else {
                    None
                };
                PrintableQuestion {
                    position: item.position,
                    prompt: item.prompt,
                    answer_kind: item.answer.answer_kind(),
                    layout: item.layout,
                    parts,
                }
            })
            .collect();

        Ok(PrintableWorksheet {
            worksheet_id: ws.id,
            short_code: ws.short_code,
            kind: ws.kind,
            student_name: student.name,
            track: ws.track,
            stage_id: ws.stage_id,
            created_at: ws.created_at,
            question_count: ws.question_count,
            target_minutes,
            print_style,
            questions_per_page,
            questions,
        })
    }

    /// Comando separado para obter o gabarito a partir do snapshot da folha.
    pub async fn get_answer_key(&self, worksheet_id: &str) -> Result<AnswerKey> {
        let trimmed = worksheet_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador da folha é obrigatório.".to_string(),
            ));
        }

        let ws = self
            .stores
            .worksheets
            .find_by_id(trimmed)
            .await?
            .ok_or_else(|| CoreError::NotFound("Folha não encontrada.".to_string()))?;

        let snapshot = parse_snapshot(&ws.items_json)?;
        let items = snapshot
            .items
            .into_iter()
            .map(|item| AnswerKeyItem {
                position: item.position,
                stage_id: item.stage_id,
                expected_display: item.answer.to_engine_answer().to_string(),
            })
            .collect();

        Ok(AnswerKey {
            worksheet_id: ws.id,
            short_code: ws.short_code,
            kind: ws.kind,
            stage_id: ws.stage_id,
            items,
        })
    }

    /// Incrementa `printed_count` (informativo, chamado no evento `afterprint`).
    pub async fn mark_worksheet_printed(&self, worksheet_id: &str) -> Result<WorksheetSummary> {
        let trimmed = worksheet_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador da folha é obrigatório.".to_string(),
            ));
        }
        let now = format_utc_rfc3339(self.clock.now_unix_seconds());
        let updated = self
            .stores
            .worksheets
            .increment_printed_count(trimmed, &now)
            .await?;
        Ok(updated.to_summary())
    }

    /// Corrige uma folha de treino (`kind = practice`) em UMA transação atômica.
    pub async fn grade_worksheet(
        &self,
        student_id: &str,
        worksheet_id: &str,
        submission: &GradeSubmission,
        total_seconds: u32,
        tz_offset_minutes: i32,
    ) -> Result<GradedWorksheetResult> {
        validate_tz_offset(tz_offset_minutes)?;
        if !(WORKSHEET_MIN_TOTAL_SECONDS..=WORKSHEET_MAX_TOTAL_SECONDS).contains(&total_seconds) {
            return Err(CoreError::Validation(format!(
                "Tempo total da folha deve estar entre {WORKSHEET_MIN_TOTAL_SECONDS} e {WORKSHEET_MAX_TOTAL_SECONDS} segundos."
            )));
        }

        let student = self
            .require_active_student_for_worksheet(student_id)
            .await?;
        let trimmed_ws_id = worksheet_id.trim();
        if trimmed_ws_id.is_empty() {
            return Err(CoreError::Validation(
                "Identificador da folha é obrigatório.".to_string(),
            ));
        }

        let ws = self
            .stores
            .worksheets
            .find_by_id(trimmed_ws_id)
            .await?
            .ok_or_else(|| CoreError::NotFound("Folha não encontrada.".to_string()))?;

        if ws.student_id != student.id {
            return Err(CoreError::Validation(
                "Esta folha pertence a outro aluno.".to_string(),
            ));
        }
        if ws.kind != WorksheetKind::Practice {
            return Err(CoreError::Validation(
                "Folha de nivelamento deve ser corrigida por grade_placement_worksheet."
                    .to_string(),
            ));
        }
        if ws.status != WorksheetStatus::Pending {
            return Err(CoreError::Conflict(
                "Esta folha já foi corrigida anteriormente.".to_string(),
            ));
        }

        let ws_stage = ws.stage_id.clone().ok_or_else(|| {
            CoreError::Database("Folha de treino sem etapa registrada.".to_string())
        })?;
        let snapshot = parse_snapshot(&ws.items_json)?;
        let evaluated = evaluate_submission_against_snapshot(
            &snapshot,
            WORKSHEET_PRACTICE_QUESTION_COUNT,
            submission,
        )?;

        let now_unix = self.clock.now_unix_seconds();
        let now = format_utc_rfc3339(now_unix);
        let block_result_id = Uuid::now_v7().to_string();

        let mut correct_count: u32 = 0;
        let mut attempts: Vec<AttemptRecord> =
            Vec::with_capacity(WORKSHEET_PRACTICE_QUESTION_COUNT);
        let mut review: Vec<WorksheetReviewItem> = Vec::new();

        for (snap_item, eval_item) in snapshot.items.iter().zip(evaluated) {
            let expected_display = snap_item.answer.to_engine_answer().to_string();
            let (is_correct, given_answer, reason) = match eval_item {
                EvaluatedSubmissionItem::Answer {
                    given_trimmed,
                    is_correct,
                    reason,
                } => (is_correct, Some(given_trimmed), reason),
                EvaluatedSubmissionItem::Mark { is_correct } => (
                    is_correct,
                    None,
                    if is_correct {
                        None
                    } else {
                        Some(IncorrectReason::Wrong)
                    },
                ),
            };

            if is_correct {
                correct_count = correct_count.saturating_add(1);
            } else {
                review.push(WorksheetReviewItem {
                    position: snap_item.position,
                    prompt: snap_item.prompt.clone(),
                    expected_display: expected_display.clone(),
                    given_answer: given_answer.clone(),
                    reason,
                });
            }

            let error_tag = if is_correct {
                None
            } else {
                format_worksheet_error_tags(&snap_item.error_tags, reason)
            };

            attempts.push(AttemptRecord {
                id: Uuid::now_v7().to_string(),
                block_result_id: block_result_id.clone(),
                student_id: student.id.clone(),
                stage_id: ws_stage.clone(),
                origin: BlockOrigin::Paper,
                position: snap_item.position,
                prompt: snap_item.prompt.clone(),
                expected_answer: expected_display,
                given_answer,
                is_correct,
                elapsed_ms: None,
                error_tag,
                created_at: now.clone(),
                updated_at: now.clone(),
                deleted_at: None,
            });
        }

        let current_state = match self
            .stores
            .progress
            .get_by_student_and_track(&student.id, ws.track)
            .await?
        {
            Some(rec) => rec.to_progress_state(),
            None => ProgressState::initial(ws.track),
        };

        let progress_applied = current_state.current_stage == ws_stage;
        let eval_state = ProgressState {
            track: ws.track,
            current_stage: ws_stage.clone(),
            consecutive_approvals: current_state.consecutive_approvals,
            time_goal_tightened: current_state.time_goal_tightened,
            placed_by_placement: current_state.placed_by_placement,
        };

        let question_count = WORKSHEET_PRACTICE_QUESTION_COUNT as u32;
        let pace_percent = self.get_student_pace_internal(&student.id).await?;
        let evaluation = evaluate_block_with_pace(
            &eval_state,
            &BlockInput {
                question_count,
                correct_count,
                total_seconds,
            },
            pace_percent,
        )?;

        let block_result = BlockResultRecord {
            id: block_result_id,
            student_id: student.id.clone(),
            track: ws.track,
            stage_id: ws_stage,
            origin: BlockOrigin::Paper,
            session_id: None,
            worksheet_id: Some(ws.id.clone()),
            seed: ws.seed.clone(),
            question_count,
            correct_count,
            total_seconds,
            avg_seconds_per_question: total_seconds / question_count,
            outcome: evaluation.outcome,
            engine_version: ws.engine_version,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        };

        let progress_record = if progress_applied {
            Some(StudentProgressRecord {
                id: Uuid::now_v7().to_string(),
                student_id: student.id.clone(),
                track: evaluation.new_state.track,
                current_stage_id: evaluation.new_state.current_stage.clone(),
                consecutive_approvals: evaluation.new_state.consecutive_approvals,
                time_goal_tightened: evaluation.new_state.time_goal_tightened,
                placed_by_placement: evaluation.new_state.placed_by_placement,
                created_at: now.clone(),
                updated_at: now.clone(),
                deleted_at: None,
            })
        } else {
            None
        };

        if let Some(tx_manager) = &self.stores.tx_manager {
            let sid = student.id.clone();
            let ws_id = ws.id.clone();
            let ts = now.clone();
            let br = block_result.clone();
            let atts = attempts.clone();
            let pr = progress_record.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let sid = sid.clone();
                    let ws_id = ws_id.clone();
                    let ts = ts.clone();
                    let mut br = br.clone();
                    let atts = atts.clone();
                    let pr = pr.clone();
                    Box::pin(async move {
                        let session = get_or_create_daily_session(
                            tx.sessions(),
                            &sid,
                            now_unix,
                            &ts,
                            tz_offset_minutes,
                            SessionOrigin::Paper,
                        )
                        .await?;
                        br.session_id = Some(session.id);
                        tx.blocks().insert_block_result(&br).await?;
                        tx.blocks().insert_attempts(&atts).await?;
                        if let Some(prog) = &pr {
                            tx.progress().upsert(prog).await?;
                        }
                        tx.worksheets()
                            .mark_graded(&ws_id, &ts, Some(total_seconds), &ts)
                            .await?;
                        tx.audit()
                            .record(&CreateAuditLogInput {
                                action: "worksheet.graded".to_string(),
                                entity: "worksheet".to_string(),
                                entity_id: Some(ws_id),
                            })
                            .await?;
                        Ok(())
                    })
                },
            )
            .await?;
        } else {
            let session = get_or_create_daily_session(
                self.stores.sessions.as_ref(),
                &student.id,
                now_unix,
                &now,
                tz_offset_minutes,
                SessionOrigin::Paper,
            )
            .await?;
            let mut br = block_result;
            br.session_id = Some(session.id);
            self.stores.blocks.insert_block_result(&br).await?;
            self.stores.blocks.insert_attempts(&attempts).await?;
            if let Some(prog) = &progress_record {
                self.stores.progress.upsert(prog).await?;
            }
            self.stores
                .worksheets
                .mark_graded(&ws.id, &now, Some(total_seconds), &now)
                .await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "worksheet.graded".to_string(),
                    entity: "worksheet".to_string(),
                    entity_id: Some(ws.id),
                })
                .await?;
        }

        Ok(GradedWorksheetResult {
            short_code: ws.short_code,
            progress_applied,
            evaluation,
            review,
        })
    }

    /// Corrige uma folha de nivelamento fixa (`kind = placement`), sem `total_seconds`,
    /// gravando `student_progress` via `ProgressState::from_placement` e sem criar `block_result`/`attempt`.
    pub async fn grade_placement_worksheet(
        &self,
        student_id: &str,
        worksheet_id: &str,
        submission: &GradeSubmission,
    ) -> Result<PlacementResult> {
        let student = self
            .require_active_student_for_worksheet(student_id)
            .await?;
        let trimmed_ws_id = worksheet_id.trim();
        if trimmed_ws_id.is_empty() {
            return Err(CoreError::Validation(
                "Identificador da folha é obrigatório.".to_string(),
            ));
        }

        let ws = self
            .stores
            .worksheets
            .find_by_id(trimmed_ws_id)
            .await?
            .ok_or_else(|| CoreError::NotFound("Folha não encontrada.".to_string()))?;

        if ws.student_id != student.id {
            return Err(CoreError::Validation(
                "Esta folha pertence a outro aluno.".to_string(),
            ));
        }
        if ws.kind != WorksheetKind::Placement {
            return Err(CoreError::Validation(
                "Folha de treino deve ser corrigida por grade_worksheet.".to_string(),
            ));
        }
        if ws.status != WorksheetStatus::Pending {
            return Err(CoreError::Conflict(
                "Esta folha já foi corrigida anteriormente.".to_string(),
            ));
        }

        let expected_count =
            usize::from(ws.track.stage_count()) * (FIXED_QUESTIONS_PER_STAGE as usize);
        let snapshot = parse_snapshot(&ws.items_json)?;
        let evaluated =
            evaluate_submission_against_snapshot(&snapshot, expected_count, submission)?;

        let mut samples: Vec<StageSample> = Vec::with_capacity(usize::from(ws.track.stage_count()));
        for (stage_idx, chunk) in evaluated
            .as_chunks::<{ FIXED_QUESTIONS_PER_STAGE as usize }>()
            .0
            .iter()
            .enumerate()
        {
            let stage_num = u8::try_from(stage_idx + 1).map_err(|_| {
                CoreError::Validation("Índice de etapa inválido na folha.".to_string())
            })?;
            let stage = StageId::new(ws.track, stage_num)?;
            let correct = chunk
                .iter()
                .filter(|item| match item {
                    EvaluatedSubmissionItem::Answer { is_correct, .. } => *is_correct,
                    EvaluatedSubmissionItem::Mark { is_correct } => *is_correct,
                })
                .count() as u32;
            samples.push(StageSample { stage, correct });
        }

        let result = evaluate_fixed_placement(ws.track, &samples)?;
        let state = ProgressState::from_placement(&result);
        let now = format_utc_rfc3339(self.clock.now_unix_seconds());
        let progress_record = StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student.id,
            track: state.track,
            current_stage_id: state.current_stage,
            consecutive_approvals: state.consecutive_approvals,
            time_goal_tightened: state.time_goal_tightened,
            placed_by_placement: state.placed_by_placement,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        };

        if let Some(tx_manager) = &self.stores.tx_manager {
            let pr = progress_record.clone();
            let ws_id = ws.id.clone();
            let ts = now.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let pr = pr.clone();
                    let ws_id = ws_id.clone();
                    let ts = ts.clone();
                    Box::pin(async move {
                        tx.progress().upsert(&pr).await?;
                        tx.worksheets().mark_graded(&ws_id, &ts, None, &ts).await?;
                        tx.audit()
                            .record(&CreateAuditLogInput {
                                action: "worksheet.placement_graded".to_string(),
                                entity: "worksheet".to_string(),
                                entity_id: Some(ws_id),
                            })
                            .await?;
                        Ok(())
                    })
                },
            )
            .await?;
        } else {
            self.stores.progress.upsert(&progress_record).await?;
            self.stores
                .worksheets
                .mark_graded(&ws.id, &now, None, &now)
                .await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "worksheet.placement_graded".to_string(),
                    entity: "worksheet".to_string(),
                    entity_id: Some(ws.id),
                })
                .await?;
        }

        Ok(result)
    }
}
