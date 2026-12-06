use crate::domain::{
    AnswerKind, CreateAuditLogInput, PlacementQuestion, PlacementStep, StudentProgressRecord,
};
use crate::engine::{check_answer, generate_block, Answer, Question, Track};
use crate::error::{CoreError, Result};
use crate::progress::{AdaptivePlacement, ProgressState, ADAPTIVE_MAX_QUESTIONS_PER_STAGE};
use crate::services::clock::format_utc_rfc3339;
use crate::services::CoreServices;
use crate::store::{run_in_tx, TransactionPolicy};
use std::collections::{HashMap, VecDeque};
use std::sync::PoisonError;
use uuid::Uuid;

pub const MAX_PENDING_PLACEMENTS: usize = 8;

#[derive(Debug, Clone)]
pub(crate) struct PendingPlacement {
    pub placement_id: String,
    pub student_id: String,
    pub machine: AdaptivePlacement,
    pub stage_questions: Vec<Question>,
    pub stage_index: usize,
    pub question_number: u32,
}

#[derive(Debug, Default)]
pub(crate) struct PendingPlacementStore {
    order: VecDeque<String>,
    entries: HashMap<String, PendingPlacement>,
}

impl PendingPlacementStore {
    pub(crate) fn insert(&mut self, placement: PendingPlacement) {
        let id = placement.placement_id.clone();
        while self.entries.len() >= MAX_PENDING_PLACEMENTS {
            if let Some(oldest_id) = self.order.pop_front() {
                self.entries.remove(&oldest_id);
            } else {
                break;
            }
        }
        self.order.push_back(id.clone());
        self.entries.insert(id, placement);
    }

    pub(crate) fn remove(&mut self, placement_id: &str) -> Option<PendingPlacement> {
        let removed = self.entries.remove(placement_id)?;
        if let Some(pos) = self.order.iter().position(|k| k == placement_id) {
            self.order.remove(pos);
        }
        Some(removed)
    }

    pub(crate) fn contains(&self, placement_id: &str) -> bool {
        self.entries.contains_key(placement_id)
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

fn to_placement_question(q: &Question) -> PlacementQuestion {
    PlacementQuestion {
        prompt: q.prompt.clone(),
        answer_kind: answer_kind_of(&q.answer),
        layout: q.layout,
    }
}

impl CoreServices {
    async fn require_valid_placement_student(&self, student_id: &str) -> Result<()> {
        let trimmed = student_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do aluno é obrigatório para o nivelamento.".to_string(),
            ));
        }
        let student = self
            .stores
            .students
            .find_by_id(trimmed)
            .await?
            .ok_or_else(|| {
                CoreError::Validation("Aluno inválido ou não encontrado.".to_string())
            })?;

        if !student.active || student.deleted_at.is_some() {
            return Err(CoreError::Validation(
                "O aluno informado está arquivado ou inativo.".to_string(),
            ));
        }
        Ok(())
    }

    /// Inicia um nivelamento adaptativo na tela para a trilha informada.
    /// Nunca expõe etapa, gabarito nem tags no DTO retornado.
    pub async fn start_placement(&self, student_id: &str, track: Track) -> Result<PlacementStep> {
        self.require_valid_placement_student(student_id).await?;
        self.require_track_unlocked(student_id, track).await?;

        let machine = AdaptivePlacement::new(track);
        let seed = self.seed_source.next_seed();
        let stage_questions = generate_block(
            machine.current_stage(),
            seed,
            ADAPTIVE_MAX_QUESTIONS_PER_STAGE as usize,
        )?;

        let first_question = stage_questions.first().ok_or_else(|| {
            CoreError::Validation("Falha ao gerar questão inicial de nivelamento.".to_string())
        })?;
        let dto_question = to_placement_question(first_question);
        let placement_id = Uuid::now_v7().to_string();

        let pending = PendingPlacement {
            placement_id: placement_id.clone(),
            student_id: student_id.trim().to_string(),
            machine,
            stage_questions,
            stage_index: 0,
            question_number: 1,
        };

        {
            let mut guard = self
                .pending_placements
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            guard.insert(pending);
        }

        Ok(PlacementStep::InProgress {
            placement_id,
            question: dto_question,
            question_number: 1,
        })
    }

    /// Processa uma resposta no nivelamento adaptativo em andamento.
    /// Ao finalizar, persiste `student_progress` via `ProgressState::from_placement` em uma transação,
    /// sem criar `block_result` nem `attempt`.
    pub async fn placement_answer(
        &self,
        placement_id: &str,
        given_answer: &str,
    ) -> Result<PlacementStep> {
        let trimmed_id = placement_id.trim();
        if trimmed_id.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do nivelamento é obrigatório.".to_string(),
            ));
        }

        let mut pending = {
            let mut guard = self
                .pending_placements
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            guard.remove(trimmed_id).ok_or_else(|| {
                CoreError::Validation(
                    "Nivelamento desconhecido, já finalizado ou descartado.".to_string(),
                )
            })?
        };

        // Revalida aluno ativo antes de gravar ou continuar; em falha, não grava nada.
        self.require_valid_placement_student(&pending.student_id)
            .await?;

        let Some(current_question) = pending.stage_questions.get(pending.stage_index) else {
            return Err(CoreError::Validation(
                "Estado interno do nivelamento inconsistente.".to_string(),
            ));
        };

        let is_correct = check_answer(current_question, given_answer);
        let prev_stage = pending.machine.current_stage().clone();
        pending.machine.record_answer(is_correct)?;

        if pending.machine.is_finished() {
            let result = pending.machine.result().ok_or_else(|| {
                CoreError::Validation("Resultado do nivelamento indisponível.".to_string())
            })?;
            let state = ProgressState::from_placement(&result);
            let now = format_utc_rfc3339(self.clock.now_unix_seconds());
            let record = StudentProgressRecord {
                id: Uuid::now_v7().to_string(),
                student_id: pending.student_id.clone(),
                track: state.track,
                current_stage_id: state.current_stage,
                consecutive_approvals: state.consecutive_approvals,
                time_goal_tightened: state.time_goal_tightened,
                placed_by_placement: state.placed_by_placement,
                created_at: now.clone(),
                updated_at: now,
                deleted_at: None,
            };

            let persist_res = if let Some(tx_manager) = &self.stores.tx_manager {
                let rec = record.clone();
                run_in_tx(
                    tx_manager.as_ref(),
                    &TransactionPolicy::default(),
                    move |tx| {
                        let rec = rec.clone();
                        Box::pin(async move {
                            let saved = tx.progress().upsert(&rec).await?;
                            tx.audit()
                                .record(&CreateAuditLogInput {
                                    action: "placement.completed".to_string(),
                                    entity: "student_progress".to_string(),
                                    entity_id: Some(saved.id),
                                })
                                .await?;
                            Ok(())
                        })
                    },
                )
                .await
            } else {
                let saved = self.stores.progress.upsert(&record).await?;
                self.stores
                    .audit
                    .record(&CreateAuditLogInput {
                        action: "placement.completed".to_string(),
                        entity: "student_progress".to_string(),
                        entity_id: Some(saved.id),
                    })
                    .await?;
                Ok(())
            };

            persist_res?;

            return Ok(PlacementStep::Finished { result });
        }

        // Ainda em andamento: avançou de etapa ou segue na mesma etapa
        let next_stage = pending.machine.current_stage().clone();
        if next_stage != prev_stage {
            let seed = self.seed_source.next_seed();
            pending.stage_questions =
                generate_block(&next_stage, seed, ADAPTIVE_MAX_QUESTIONS_PER_STAGE as usize)?;
            pending.stage_index = 0;
        } else {
            pending.stage_index = pending.stage_index.saturating_add(1);
        }

        let next_question = pending
            .stage_questions
            .get(pending.stage_index)
            .ok_or_else(|| {
                CoreError::Validation(
                    "Questão seguinte de nivelamento fora dos limites da etapa.".to_string(),
                )
            })?;
        let dto_question = to_placement_question(next_question);
        pending.question_number = pending.question_number.saturating_add(1);
        let question_number = pending.question_number;
        let out_placement_id = pending.placement_id.clone();

        {
            let mut guard = self
                .pending_placements
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if !guard.contains(&pending.placement_id) {
                guard.insert(pending);
            }
        }

        Ok(PlacementStep::InProgress {
            placement_id: out_placement_id,
            question: dto_question,
            question_number,
        })
    }

    /// Descarta um nivelamento em andamento sem gravar nada no banco.
    pub fn abort_placement(&self, placement_id: &str) -> Result<()> {
        let trimmed_id = placement_id.trim();
        if trimmed_id.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do nivelamento é obrigatório.".to_string(),
            ));
        }

        let removed = {
            let mut guard = self
                .pending_placements
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            guard.remove(trimmed_id)
        };

        if removed.is_none() {
            return Err(CoreError::Validation(
                "Nivelamento desconhecido ou já finalizado.".to_string(),
            ));
        }

        Ok(())
    }
}
