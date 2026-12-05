use crate::engine::{StageId, Track};
use crate::error::{CoreError, Result};
use crate::levels;
use crate::progress::placement::PlacementResult;
use serde::{Deserialize, Serialize};

pub const CONSECUTIVE_APPROVALS_TO_TIGHTEN: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressState {
    pub track: Track,
    pub current_stage: StageId,
    pub consecutive_approvals: u32,
    pub time_goal_tightened: bool,
    pub placed_by_placement: bool,
}

impl ProgressState {
    /// Estado inicial de uma trilha: etapa `01`, contadores zerados e flags falsas.
    pub fn initial(track: Track) -> Self {
        Self {
            track,
            current_stage: levels::first_stage(track),
            consecutive_approvals: 0,
            time_goal_tightened: false,
            placed_by_placement: false,
        }
    }

    /// Constrói o estado inicial a partir do resultado de um nivelamento (adaptativo ou fixo).
    pub fn from_placement(result: &PlacementResult) -> Self {
        Self {
            track: result.track,
            current_stage: result.placed_stage.clone(),
            consecutive_approvals: 0,
            time_goal_tightened: false,
            placed_by_placement: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Advance,
    Repeat,
    Regress,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockInput {
    pub question_count: u32,
    pub correct_count: u32,
    pub total_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockEvaluation {
    pub accuracy_percent: u32,
    pub avg_millis_per_question: u64,
    pub goal_seconds: u32,
    pub outcome: Outcome,
    pub next_stage: StageId,
    pub track_completed: bool,
    pub new_state: ProgressState,
}

/// Avalia um bloco concluído (Modo Tela ou Modo Papel) usando aritmética puramente inteira
/// com ritmo padrão de 100%.
pub fn evaluate_block(state: &ProgressState, input: &BlockInput) -> Result<BlockEvaluation> {
    evaluate_block_with_pace(state, input, levels::DEFAULT_PACE_PERCENT)
}

/// Avalia um bloco concluído (Modo Tela ou Modo Papel) usando aritmética puramente inteira.
///
/// A meta de tempo utilizada é `levels::scaled_goal_seconds(&state.current_stage, state.time_goal_tightened, pace_percent)`
/// avaliada **antes** da transição de estado.
pub fn evaluate_block_with_pace(
    state: &ProgressState,
    input: &BlockInput,
    pace_percent: u32,
) -> Result<BlockEvaluation> {
    state.current_stage.validate()?;
    if state.current_stage.track != state.track {
        return Err(CoreError::Validation(format!(
            "Estado inconsistente: trilha '{}' diverge da etapa '{}'",
            state.track, state.current_stage
        )));
    }
    if input.question_count == 0 {
        return Err(CoreError::Validation(
            "O número de questões do bloco deve ser maior que zero.".to_string(),
        ));
    }
    if input.correct_count > input.question_count {
        return Err(CoreError::Validation(format!(
            "Número de acertos ({}) não pode exceder o número de questões ({}).",
            input.correct_count, input.question_count
        )));
    }

    let info = levels::stage_info(&state.current_stage)?;
    let goal_seconds = levels::scaled_goal_seconds(
        &state.current_stage,
        state.time_goal_tightened,
        pace_percent,
    )?;

    let count = u64::from(input.question_count);
    let correct = u64::from(input.correct_count);
    let total_secs = u64::from(input.total_seconds);
    let goal_secs = u64::from(goal_seconds);

    let accuracy_percent = ((correct * 100) / count) as u32;
    let avg_millis_per_question = (total_secs * 1000) / count;

    let acerto_ok_90 = correct * 100 >= 90 * count;
    let acerto_ok_80 = correct * 100 >= 80 * count;
    let tempo_ok = total_secs <= goal_secs * count;

    let outcome = if acerto_ok_90 && tempo_ok {
        Outcome::Advance
    } else if acerto_ok_90 || acerto_ok_80 || info.is_first {
        Outcome::Repeat
    } else {
        Outcome::Regress
    };

    let (next_stage, track_completed, new_state) = match outcome {
        Outcome::Advance => {
            let consecutive = state.consecutive_approvals.saturating_add(1);
            let tightened =
                state.time_goal_tightened || consecutive >= CONSECUTIVE_APPROVALS_TO_TIGHTEN;
            let (target_stage, completed) = match levels::next_stage(&state.current_stage) {
                Some(next) => (next, false),
                None => (state.current_stage.clone(), true),
            };
            let updated = ProgressState {
                track: state.track,
                current_stage: target_stage.clone(),
                consecutive_approvals: consecutive,
                time_goal_tightened: tightened,
                placed_by_placement: state.placed_by_placement,
            };
            (target_stage, completed, updated)
        }
        Outcome::Repeat => {
            let target_stage = state.current_stage.clone();
            let updated = ProgressState {
                track: state.track,
                current_stage: target_stage.clone(),
                consecutive_approvals: 0,
                time_goal_tightened: state.time_goal_tightened,
                placed_by_placement: state.placed_by_placement,
            };
            (target_stage, false, updated)
        }
        Outcome::Regress => {
            let target_stage = levels::previous_stage(&state.current_stage)
                .unwrap_or_else(|| levels::first_stage(state.track));
            let updated = ProgressState {
                track: state.track,
                current_stage: target_stage.clone(),
                consecutive_approvals: 0,
                time_goal_tightened: false,
                placed_by_placement: state.placed_by_placement,
            };
            (target_stage, false, updated)
        }
    };

    Ok(BlockEvaluation {
        accuracy_percent,
        avg_millis_per_question,
        goal_seconds,
        outcome,
        next_stage,
        track_completed,
        new_state,
    })
}
