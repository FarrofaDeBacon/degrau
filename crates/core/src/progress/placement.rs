use crate::engine::{StageId, Track};
use crate::error::{CoreError, Result};
use crate::levels;
use serde::{Deserialize, Serialize};

pub const ADAPTIVE_MASTERY_STREAK: u32 = 5;
pub const ADAPTIVE_STOP_ERROR_STREAK: u32 = 2;
pub const ADAPTIVE_MAX_QUESTIONS_PER_STAGE: u32 = 15;
pub const FIXED_QUESTIONS_PER_STAGE: u32 = 4;
pub const FIXED_STOP_MAX_CORRECT: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementResult {
    pub track: Track,
    pub placed_stage: StageId,
    pub last_mastered: Option<StageId>,
    pub questions_asked: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageSample {
    pub stage: StageId,
    pub correct: u32,
}

fn placed_stage_from_mastered(track: Track, last_mastered: Option<&StageId>) -> StageId {
    match last_mastered {
        Some(mastered) => {
            levels::previous_stage(mastered).unwrap_or_else(|| levels::first_stage(track))
        }
        None => levels::first_stage(track),
    }
}

/// Máquina de estados pura para o nivelamento adaptativo (Modo Tela).
///
/// O fornecimento das questões utiliza `engine::generate_block`; esta máquina
/// recebe apenas o desfecho (`correct: bool`) de cada questão respondida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptivePlacement {
    track: Track,
    current_stage: StageId,
    last_mastered: Option<StageId>,
    correct_streak: u32,
    error_streak: u32,
    stage_questions: u32,
    questions_asked: u32,
    finished: bool,
}

impl AdaptivePlacement {
    /// Inicia um nivelamento adaptativo na etapa `01` da trilha.
    pub fn new(track: Track) -> Self {
        Self {
            track,
            current_stage: levels::first_stage(track),
            last_mastered: None,
            correct_streak: 0,
            error_streak: 0,
            stage_questions: 0,
            questions_asked: 0,
            finished: false,
        }
    }

    pub fn current_stage(&self) -> &StageId {
        &self.current_stage
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Registra o resultado de uma resposta. Retorna erro se o nivelamento já terminou.
    pub fn record_answer(&mut self, correct: bool) -> Result<()> {
        if self.finished {
            return Err(CoreError::Validation(
                "Nivelamento adaptativo já foi finalizado.".to_string(),
            ));
        }

        self.questions_asked = self.questions_asked.saturating_add(1);
        self.stage_questions = self.stage_questions.saturating_add(1);

        if correct {
            self.error_streak = 0;
            self.correct_streak = self.correct_streak.saturating_add(1);

            if self.correct_streak >= ADAPTIVE_MASTERY_STREAK {
                self.last_mastered = Some(self.current_stage.clone());
                self.correct_streak = 0;
                self.error_streak = 0;
                self.stage_questions = 0;

                match levels::next_stage(&self.current_stage) {
                    Some(next) => self.current_stage = next,
                    None => self.finished = true,
                }
                return Ok(());
            }
        } else {
            self.correct_streak = 0;
            self.error_streak = self.error_streak.saturating_add(1);

            if self.error_streak >= ADAPTIVE_STOP_ERROR_STREAK {
                self.finished = true;
                return Ok(());
            }
        }

        if self.stage_questions >= ADAPTIVE_MAX_QUESTIONS_PER_STAGE {
            self.finished = true;
        }

        Ok(())
    }

    /// Retorna o resultado final somente quando `is_finished() == true`.
    pub fn result(&self) -> Option<PlacementResult> {
        if !self.finished {
            return None;
        }
        Some(PlacementResult {
            track: self.track,
            placed_stage: placed_stage_from_mastered(self.track, self.last_mastered.as_ref()),
            last_mastered: self.last_mastered.clone(),
            questions_asked: self.questions_asked,
        })
    }
}

/// Avalia o nivelamento fixo (Modo Papel): 4 questões por etapa em ordem contígua a partir da `01`.
pub fn evaluate_fixed_placement(track: Track, samples: &[StageSample]) -> Result<PlacementResult> {
    if samples.is_empty() {
        return Err(CoreError::Validation(
            "O nivelamento fixo exige pelo menos uma amostra de etapa.".to_string(),
        ));
    }

    let max_stages = usize::from(track.stage_count());
    if samples.len() > max_stages {
        return Err(CoreError::Validation(format!(
            "Número de amostras ({}) excede o total de etapas da trilha '{}' ({}).",
            samples.len(),
            track,
            max_stages
        )));
    }

    for (idx, sample) in samples.iter().enumerate() {
        sample.stage.validate()?;
        if sample.stage.track != track {
            return Err(CoreError::Validation(format!(
                "Amostra na posição {} pertence à trilha '{}', mas o nivelamento é de '{}'.",
                idx + 1,
                sample.stage.track,
                track
            )));
        }
        let expected_number = u8::try_from(idx + 1).map_err(|_| {
            CoreError::Validation("Índice de amostra fora do intervalo suportado.".to_string())
        })?;
        if sample.stage.number != expected_number {
            return Err(CoreError::Validation(format!(
                "Amostras devem estar em ordem contígua a partir da etapa 01 (esperado '{}.{:02}', recebido '{}').",
                track, expected_number, sample.stage
            )));
        }
        if sample.correct > FIXED_QUESTIONS_PER_STAGE {
            return Err(CoreError::Validation(format!(
                "Acertos inválidos em '{}': {} (máximo {} questões por etapa).",
                sample.stage, sample.correct, FIXED_QUESTIONS_PER_STAGE
            )));
        }
    }

    let mut last_mastered: Option<StageId> = None;
    for sample in samples {
        if sample.correct <= FIXED_STOP_MAX_CORRECT {
            break;
        }
        last_mastered = Some(sample.stage.clone());
    }

    let questions_asked = u32::try_from(samples.len())
        .unwrap_or(u32::MAX)
        .saturating_mul(FIXED_QUESTIONS_PER_STAGE);

    Ok(PlacementResult {
        track,
        placed_stage: placed_stage_from_mastered(track, last_mastered.as_ref()),
        last_mastered,
        questions_asked,
    })
}
