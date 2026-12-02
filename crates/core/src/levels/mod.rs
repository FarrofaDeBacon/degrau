//! Catálogo puro de etapas, navegação entre níveis e metas de tempo em segundos inteiros.
//!
//! Nomes legíveis das etapas não pertencem ao core; ficam em i18n no frontend
//! sob a chave `stage.<track>.<nn>`.

use crate::engine::{StageId, Track};
use crate::error::{CoreError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageInfo {
    pub id: StageId,
    pub index: u8,
    pub is_first: bool,
    pub is_last: bool,
    pub initial_goal_seconds: u32,
    pub floor_goal_seconds: u32,
}

/// Retorna a primeira etapa (`01`) da trilha.
pub const fn first_stage(track: Track) -> StageId {
    StageId { track, number: 1 }
}

/// Retorna a última etapa da trilha.
pub const fn last_stage(track: Track) -> StageId {
    StageId {
        track,
        number: track.stage_count(),
    }
}

/// Retorna a etapa seguinte na mesma trilha, ou `None` se for a última (ou inválida).
pub fn next_stage(stage: &StageId) -> Option<StageId> {
    if stage.validate().is_err() {
        return None;
    }
    let max = stage.track.stage_count();
    if stage.number >= max {
        None
    } else {
        Some(StageId {
            track: stage.track,
            number: stage.number + 1,
        })
    }
}

/// Retorna a etapa anterior na mesma trilha, ou `None` se for a primeira (ou inválida).
pub fn previous_stage(stage: &StageId) -> Option<StageId> {
    if stage.validate().is_err() {
        return None;
    }
    if stage.number <= 1 {
        None
    } else {
        Some(StageId {
            track: stage.track,
            number: stage.number - 1,
        })
    }
}

fn initial_goal_for_valid_stage(stage: &StageId) -> Result<u32> {
    stage.validate()?;
    let goal = match (stage.track, stage.number) {
        (Track::Addition, 1..=4) => 12,
        (Track::Addition, 5..=8) => 20,
        (Track::Addition, 9) => 35,
        (Track::Subtraction, 1..=4) => 12,
        (Track::Subtraction, 5..=8) => 20,
        (Track::Subtraction, 9) => 35,
        (Track::Multiplication, 1..=5) => 12,
        (Track::Multiplication, 6) => 20,
        (Track::Multiplication, 7) => 35,
        (Track::Division, 1) => 12,
        (Track::Division, 2..=3) => 20,
        (Track::Division, 4..=5) => 35,
        _ => {
            return Err(CoreError::Validation(format!(
                "Etapa sem meta definida: {stage}"
            )))
        }
    };
    Ok(goal)
}

/// Calcula o piso da meta de tempo: `ceil(inicial / 2)` em divisão inteira.
const fn floor_goal_from_initial(initial: u32) -> u32 {
    initial.div_ceil(2)
}

/// Calcula a meta apertada (-20%): `(inicial * 8 + 5) / 10`, respeitando o piso.
const fn tightened_goal_from_initial(initial: u32, floor: u32) -> u32 {
    let tightened = (initial * 8 + 5) / 10;
    if tightened < floor {
        floor
    } else {
        tightened
    }
}

/// Retorna os metadados numéricos de uma etapa válida.
pub fn stage_info(stage: &StageId) -> Result<StageInfo> {
    let initial = initial_goal_for_valid_stage(stage)?;
    let floor = floor_goal_from_initial(initial);
    let max = stage.track.stage_count();

    Ok(StageInfo {
        id: stage.clone(),
        index: stage.number,
        is_first: stage.number == 1,
        is_last: stage.number == max,
        initial_goal_seconds: initial,
        floor_goal_seconds: floor,
    })
}

/// Retorna a meta de tempo por questão em segundos inteiros (normal ou apertada).
pub fn goal_seconds(stage: &StageId, tightened: bool) -> Result<u32> {
    let initial = initial_goal_for_valid_stage(stage)?;
    if tightened {
        let floor = floor_goal_from_initial(initial);
        Ok(tightened_goal_from_initial(initial, floor))
    } else {
        Ok(initial)
    }
}
