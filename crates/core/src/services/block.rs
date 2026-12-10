use crate::domain::{
    AnswerKind, AttemptRecord, BlockOrigin, BlockResultRecord, ReviewItem, SessionOrigin,
    StartedBlock, StartedQuestion, StudentProgressOverview, StudentProgressRecord,
    SubmittedAnswerInput, SubmittedBlock, TrackProgressSummary,
};
use crate::engine::{
    check_answer_detailed, generate_block, Answer, AnswerVerdict, IncorrectReason, Question, Track,
    ENGINE_VERSION,
};
use crate::error::{CoreError, Result};
use crate::levels;
use crate::progress::{evaluate_block_with_pace, BlockInput, Outcome, ProgressState};
use crate::services::clock::{format_utc_rfc3339, validate_tz_offset};
use crate::services::daily::get_or_create_daily_session;
use crate::services::CoreServices;
use crate::store::{run_in_tx, TransactionPolicy};
use std::collections::{HashMap, VecDeque};
use std::sync::PoisonError;
use uuid::Uuid;

pub const SCREEN_BLOCK_SIZE: usize = 20;
pub const MAX_QUESTION_ELAPSED_MS: u32 = 120_000;
pub const MAX_PENDING_BLOCKS: usize = 16;

#[derive(Debug, Clone)]
pub(crate) struct PendingBlock {
    pub block_id: String,
    pub student_id: String,
    pub seed: u64,
    pub tz_offset_minutes: i32,
    pub initial_state: ProgressState,
    pub questions: Vec<Question>,
}

#[derive(Debug, Default)]
pub(crate) struct PendingBlockStore {
    order: VecDeque<String>,
    entries: HashMap<String, PendingBlock>,
}

impl PendingBlockStore {
    pub(crate) fn insert(&mut self, block: PendingBlock) {
        let id = block.block_id.clone();
        while self.entries.len() >= MAX_PENDING_BLOCKS {
            if let Some(oldest_id) = self.order.pop_front() {
                self.entries.remove(&oldest_id);
            } else {
                break;
            }
        }
        self.order.push_back(id.clone());
        self.entries.insert(id, block);
    }

    pub(crate) fn remove(&mut self, block_id: &str) -> Option<PendingBlock> {
        let removed = self.entries.remove(block_id)?;
        if let Some(pos) = self.order.iter().position(|k| k == block_id) {
            self.order.remove(pos);
        }
        Some(removed)
    }

    pub(crate) fn contains(&self, block_id: &str) -> bool {
        self.entries.contains_key(block_id)
    }
}

fn answer_kind_of(answer: &Answer) -> AnswerKind {
    match answer {
        Answer::Integer(_) => AnswerKind::Integer,
        Answer::QuotientRemainder { .. } => AnswerKind::QuotientRemainder,
        Answer::Fraction { .. } => AnswerKind::Fraction,
        Answer::Mixed { .. } => AnswerKind::Mixed,
        Answer::Decimal { .. } => AnswerKind::Decimal,
    }
}

fn format_attempt_error_tags(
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

/// Converte a soma de milissegundos em segundos inteiros arredondados ao mais próximo:
/// `(soma_ms + 500) / 1000`.
pub fn rounded_total_seconds_from_ms(total_ms: u64) -> u32 {
    let secs = total_ms.saturating_add(500) / 1000;
    u32::try_from(secs).unwrap_or(u32::MAX)
}

impl CoreServices {
    pub(crate) async fn require_active_student(&self, student_id: &str) -> Result<()> {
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
            .ok_or_else(|| CoreError::NotFound("Aluno não encontrado.".to_string()))?;

        if !student.active || student.deleted_at.is_some() {
            return Err(CoreError::Validation(
                "O aluno informado está inativo ou foi excluído.".to_string(),
            ));
        }
        Ok(())
    }

    /// Inicia um bloco de 20 questões no Modo Tela, mantendo o gabarito somente em memória no core.
    pub async fn start_block(
        &self,
        student_id: &str,
        track: Track,
        tz_offset_minutes: i32,
    ) -> Result<StartedBlock> {
        validate_tz_offset(tz_offset_minutes)?;
        self.require_active_student(student_id).await?;
        self.require_track_unlocked(student_id, track).await?;

        let initial_state = match self
            .stores
            .progress
            .get_by_student_and_track(student_id, track)
            .await?
        {
            Some(record) => record.to_progress_state(),
            None => ProgressState::initial(track),
        };

        let seed = self.seed_source.next_seed();
        let questions = generate_block(&initial_state.current_stage, seed, SCREEN_BLOCK_SIZE)?;

        let mut answer_formats: Vec<AnswerKind> = Vec::new();
        let mut started_questions: Vec<StartedQuestion> = Vec::with_capacity(questions.len());

        for (idx, q) in questions.iter().enumerate() {
            let kind = answer_kind_of(&q.answer);
            if !answer_formats.contains(&kind) {
                answer_formats.push(kind);
            }
            started_questions.push(StartedQuestion {
                position: (idx + 1) as u32,
                prompt: q.prompt.clone(),
                answer_kind: kind,
                layout: q.layout,
            });
        }

        let block_id = Uuid::now_v7().to_string();
        let stage_id = initial_state.current_stage.clone();
        let stage_intro_seen = self.is_stage_intro_seen(student_id, &stage_id).await?;
        let pending = PendingBlock {
            block_id: block_id.clone(),
            student_id: student_id.to_string(),
            seed,
            tz_offset_minutes,
            initial_state,
            questions,
        };

        {
            let mut guard = self
                .pending_blocks
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            guard.insert(pending);
        }

        Ok(StartedBlock {
            block_id,
            stage_id,
            question_count: SCREEN_BLOCK_SIZE as u32,
            answer_formats,
            stage_intro_seen,
            questions: started_questions,
        })
    }

    /// Corrige e persiste um bloco submetido pelo Modo Tela em uma única transação atômica.
    pub async fn submit_block(
        &self,
        block_id: &str,
        answers: &[SubmittedAnswerInput],
    ) -> Result<SubmittedBlock> {
        let trimmed_id = block_id.trim();
        if trimmed_id.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do bloco é obrigatório.".to_string(),
            ));
        }

        // Valida a estrutura das respostas antes de consumir o bloco pendente.
        if answers.len() != SCREEN_BLOCK_SIZE {
            return Err(CoreError::Validation(format!(
                "O bloco exige exatamente {SCREEN_BLOCK_SIZE} respostas, mas recebeu {}.",
                answers.len()
            )));
        }

        let mut by_position: Vec<Option<&SubmittedAnswerInput>> = vec![None; SCREEN_BLOCK_SIZE];
        for ans in answers {
            if ans.position == 0 || (ans.position as usize) > SCREEN_BLOCK_SIZE {
                return Err(CoreError::Validation(format!(
                    "Posição de questão fora do intervalo 1..={SCREEN_BLOCK_SIZE}: {}.",
                    ans.position
                )));
            }
            let slot = (ans.position - 1) as usize;
            if by_position[slot].is_some() {
                return Err(CoreError::Validation(format!(
                    "Posição de questão duplicada na submissão: {}.",
                    ans.position
                )));
            }
            by_position[slot] = Some(ans);
        }

        // Verifica existência antes de consumir (sem descartar em erro de validação acima).
        let pending = {
            let mut guard = self
                .pending_blocks
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            guard.remove(trimmed_id).ok_or_else(|| {
                CoreError::NotFound("Bloco desconhecido ou já submetido.".to_string())
            })?
        };

        // Revalida que o aluno continua ativo e não excluído antes de gravar.
        if let Err(err) = self.require_active_student(&pending.student_id).await {
            let mut guard = self
                .pending_blocks
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if !guard.contains(&pending.block_id) {
                guard.insert(pending);
            }
            return Err(err);
        }

        let now_unix = self.clock.now_unix_seconds();
        let now = format_utc_rfc3339(now_unix);
        let block_result_id = Uuid::now_v7().to_string();

        let mut correct_count: u32 = 0;
        let mut total_ms: u64 = 0;
        let mut attempts: Vec<AttemptRecord> = Vec::with_capacity(SCREEN_BLOCK_SIZE);
        let mut review: Vec<ReviewItem> = Vec::new();

        for (idx, question) in pending.questions.iter().enumerate() {
            let Some(ans) = by_position[idx] else {
                return Err(CoreError::Validation(format!(
                    "Resposta ausente para a posição {}.",
                    idx + 1
                )));
            };

            let capped_ms = ans.elapsed_ms.min(MAX_QUESTION_ELAPSED_MS);
            total_ms = total_ms.saturating_add(u64::from(capped_ms));

            let verdict = check_answer_detailed(question, &ans.given_answer);
            let is_correct = matches!(verdict, AnswerVerdict::Correct);
            let reason = match verdict {
                AnswerVerdict::Correct => None,
                AnswerVerdict::Incorrect(r) => Some(r),
            };
            let expected_display = question.answer.to_string();
            let trimmed_given = ans.given_answer.trim();

            if is_correct {
                correct_count = correct_count.saturating_add(1);
            } else {
                review.push(ReviewItem {
                    position: ans.position,
                    prompt: question.prompt.clone(),
                    expected_display: expected_display.clone(),
                    given_answer: trimmed_given.to_string(),
                    reason,
                });
            }

            let error_tag = if is_correct {
                None
            } else {
                format_attempt_error_tags(&question.error_tags, reason)
            };

            attempts.push(AttemptRecord {
                id: Uuid::now_v7().to_string(),
                block_result_id: block_result_id.clone(),
                student_id: pending.student_id.clone(),
                stage_id: pending.initial_state.current_stage.clone(),
                origin: BlockOrigin::Screen,
                position: ans.position,
                prompt: question.prompt.clone(),
                expected_answer: expected_display,
                given_answer: Some(trimmed_given.to_string()),
                is_correct,
                elapsed_ms: Some(capped_ms),
                error_tag,
                created_at: now.clone(),
                updated_at: now.clone(),
                deleted_at: None,
            });
        }

        let total_seconds = rounded_total_seconds_from_ms(total_ms);
        let question_count = SCREEN_BLOCK_SIZE as u32;
        let avg_seconds_per_question = total_seconds / question_count;
        let pace_percent = self.get_student_pace_internal(&pending.student_id).await?;

        let evaluation = evaluate_block_with_pace(
            &pending.initial_state,
            &BlockInput {
                question_count,
                correct_count,
                total_seconds,
            },
            pace_percent,
        )?;

        let block_result = BlockResultRecord {
            id: block_result_id,
            student_id: pending.student_id.clone(),
            track: pending.initial_state.track,
            stage_id: pending.initial_state.current_stage.clone(),
            origin: BlockOrigin::Screen,
            session_id: None,
            worksheet_id: None,
            seed: pending.seed.to_string(),
            question_count,
            correct_count,
            total_seconds,
            avg_seconds_per_question,
            outcome: evaluation.outcome,
            engine_version: ENGINE_VERSION,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        };

        let progress_record = StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: pending.student_id.clone(),
            track: evaluation.new_state.track,
            current_stage_id: evaluation.new_state.current_stage.clone(),
            consecutive_approvals: evaluation.new_state.consecutive_approvals,
            time_goal_tightened: evaluation.new_state.time_goal_tightened,
            placed_by_placement: evaluation.new_state.placed_by_placement,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        };

        let tz_offset_minutes = pending.tz_offset_minutes;
        let persist_result = if let Some(tx_manager) = &self.stores.tx_manager {
            let br = block_result.clone();
            let atts = attempts.clone();
            let pr = progress_record.clone();
            let student_id_for_tx = pending.student_id.clone();
            let now_for_tx = now.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let mut br = br.clone();
                    let atts = atts.clone();
                    let pr = pr.clone();
                    let sid = student_id_for_tx.clone();
                    let ts = now_for_tx.clone();
                    Box::pin(async move {
                        let session = get_or_create_daily_session(
                            tx.sessions(),
                            &sid,
                            now_unix,
                            &ts,
                            tz_offset_minutes,
                            SessionOrigin::Screen,
                        )
                        .await?;
                        br.session_id = Some(session.id);
                        tx.blocks().insert_block_result(&br).await?;
                        tx.blocks().insert_attempts(&atts).await?;
                        tx.progress().upsert(&pr).await?;
                        Ok(())
                    })
                },
            )
            .await
        } else {
            let session = get_or_create_daily_session(
                self.stores.sessions.as_ref(),
                &pending.student_id,
                now_unix,
                &now,
                tz_offset_minutes,
                SessionOrigin::Screen,
            )
            .await?;
            let mut br = block_result;
            br.session_id = Some(session.id);
            self.stores.blocks.insert_block_result(&br).await?;
            self.stores.blocks.insert_attempts(&attempts).await?;
            self.stores.progress.upsert(&progress_record).await?;
            Ok(())
        };

        if let Err(err) = persist_result {
            // Reinsere o bloco pendente se a persistência falhar e sofrer rollback.
            let mut guard = self
                .pending_blocks
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if !guard.contains(&pending.block_id) {
                guard.insert(pending);
            }
            return Err(err);
        }

        Ok(SubmittedBlock { evaluation, review })
    }

    /// Retorna o progresso atual em todas as trilhas do catálogo (estado inicial se ainda sem registro) e o último bloco por trilha.
    pub async fn get_progress(&self, student_id: &str) -> Result<StudentProgressOverview> {
        self.require_active_student(student_id).await?;

        let catalog = levels::track_catalog();
        let track_statuses = self.get_track_status(student_id).await?;
        let unlocked_by_track: HashMap<Track, bool> = track_statuses
            .into_iter()
            .map(|s| (s.track, s.unlocked))
            .collect();

        let stored = self.stores.progress.list_by_student(student_id).await?;
        let mut by_track: HashMap<Track, StudentProgressRecord> =
            HashMap::with_capacity(catalog.len());
        for rec in stored {
            by_track.insert(rec.track, rec);
        }
        let mut latest_placements = self.latest_graded_placement_by_track(student_id).await?;

        let mut tracks = Vec::with_capacity(catalog.len());
        for info in catalog {
            let track = info.track;
            let state = match by_track.get(&track) {
                Some(rec) => rec.to_progress_state(),
                None => ProgressState::initial(track),
            };
            let recent = self
                .stores
                .blocks
                .list_recent_blocks(student_id, Some(track), 1)
                .await?;
            let last_block = recent.into_iter().next();
            let track_completed = state.current_stage == levels::last_stage(track)
                && last_block.as_ref().is_some_and(|b| {
                    b.stage_id == state.current_stage && b.outcome == Outcome::Advance
                });
            let unlocked = unlocked_by_track.get(&track).copied().unwrap_or(false);
            let stage_intro_seen = self
                .is_stage_intro_seen(student_id, &state.current_stage)
                .await?;
            let latest_placement = latest_placements.remove(&track);

            tracks.push(TrackProgressSummary {
                track,
                current_stage: state.current_stage,
                consecutive_approvals: state.consecutive_approvals,
                time_goal_tightened: state.time_goal_tightened,
                placed_by_placement: state.placed_by_placement,
                track_completed,
                unlocked,
                stage_intro_seen,
                last_block,
                latest_placement,
            });
        }

        Ok(StudentProgressOverview {
            student_id: student_id.to_string(),
            tracks,
        })
    }
}
