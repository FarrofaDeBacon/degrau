//! Catálogo puro de etapas, navegação entre níveis e metas de tempo em segundos inteiros.
//!
//! Nomes legíveis das etapas não pertencem ao core; ficam em i18n no frontend
//! sob a chave `stage.<track>.<nn>`.

use crate::engine::{StageId, Track};
use crate::error::{CoreError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrintStyle {
    #[default]
    Horizontal,
    Stacked,
    LongDivision,
}

pub const DEFAULT_QUESTIONS_PER_PAGE: u8 = 10;
pub const STACKED_2X2_QUESTIONS_PER_PAGE: u8 = 6;

const fn default_questions_per_page() -> u8 {
    DEFAULT_QUESTIONS_PER_PAGE
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageCatalogEntry {
    pub stage_id: StageId,
    pub print_style: PrintStyle,
    #[serde(default = "default_questions_per_page")]
    pub questions_per_page: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prerequisite {
    pub track: Track,
    pub min_stage_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackInfo {
    pub track: Track,
    pub stage_count: u8,
    pub prerequisites: Vec<Prerequisite>,
    #[serde(default)]
    pub stages: Vec<StageCatalogEntry>,
}

/// Retorna o estilo de impressão de folhas de treino para uma etapa do catálogo.
/// Folhas de nivelamento são sempre impressas em estilo horizontal (regra de negócio).
pub const fn stage_print_style(stage: &StageId) -> PrintStyle {
    match (stage.track, stage.number) {
        (Track::Addition, 5..=9) => PrintStyle::Stacked,
        (Track::Subtraction, 5..=9) => PrintStyle::Stacked,
        (Track::Multiplication, 6..=7) => PrintStyle::Stacked,
        (Track::Division, 2..=5) => PrintStyle::LongDivision,
        (Track::Decimals, 5..=9 | 12..=13) => PrintStyle::Stacked,
        _ => PrintStyle::Horizontal,
    }
}

/// Indica se a etapa `stacked` alinha operandos pela vírgula decimal (`decimals.05..09`).
/// Em `decimals.12..13` o alinhamento é pela direita (como multiplicação de inteiros).
pub const fn stage_aligns_decimal_comma(stage: &StageId) -> bool {
    matches!((stage.track, stage.number), (Track::Decimals, 5..=9))
}

/// Quantidade máxima de questões por página A5 na impressão de folhas de treino.
/// Etapas de multiplicação 2×2 (`multiplication.07` e `decimals.13`) usam 6 (grade 2×3)
/// para garantir >= 28 mm livres sob o risco; demais etapas usam 10.
pub const fn stage_questions_per_page(stage: &StageId) -> u8 {
    match (stage.track, stage.number) {
        (Track::Multiplication, 7) | (Track::Decimals, 13) => STACKED_2X2_QUESTIONS_PER_PAGE,
        _ => DEFAULT_QUESTIONS_PER_PAGE,
    }
}

fn catalog_stages_for_track(track: Track) -> Vec<StageCatalogEntry> {
    (1..=track.stage_count())
        .map(|number| {
            let stage_id = StageId { track, number };
            let print_style = stage_print_style(&stage_id);
            let questions_per_page = stage_questions_per_page(&stage_id);
            StageCatalogEntry {
                stage_id,
                print_style,
                questions_per_page,
            }
        })
        .collect()
}

/// Catálogo unificado e ordenado de trilhas do Degrau (fonte única de verdade — ADR-0008).
pub fn track_catalog() -> Vec<TrackInfo> {
    vec![
        TrackInfo {
            track: Track::Addition,
            stage_count: Track::Addition.stage_count(),
            prerequisites: Vec::new(),
            stages: catalog_stages_for_track(Track::Addition),
        },
        TrackInfo {
            track: Track::Subtraction,
            stage_count: Track::Subtraction.stage_count(),
            prerequisites: Vec::new(),
            stages: catalog_stages_for_track(Track::Subtraction),
        },
        TrackInfo {
            track: Track::Multiplication,
            stage_count: Track::Multiplication.stage_count(),
            prerequisites: Vec::new(),
            stages: catalog_stages_for_track(Track::Multiplication),
        },
        TrackInfo {
            track: Track::Division,
            stage_count: Track::Division.stage_count(),
            prerequisites: Vec::new(),
            stages: catalog_stages_for_track(Track::Division),
        },
        TrackInfo {
            track: Track::Factors,
            stage_count: Track::Factors.stage_count(),
            prerequisites: vec![
                Prerequisite {
                    track: Track::Multiplication,
                    min_stage_index: 5,
                },
                Prerequisite {
                    track: Track::Division,
                    min_stage_index: 2,
                },
            ],
            stages: catalog_stages_for_track(Track::Factors),
        },
        TrackInfo {
            track: Track::Fractions,
            stage_count: Track::Fractions.stage_count(),
            prerequisites: vec![
                Prerequisite {
                    track: Track::Factors,
                    min_stage_index: 6,
                },
                Prerequisite {
                    track: Track::Multiplication,
                    min_stage_index: 5,
                },
                Prerequisite {
                    track: Track::Division,
                    min_stage_index: 3,
                },
            ],
            stages: catalog_stages_for_track(Track::Fractions),
        },
        TrackInfo {
            track: Track::Decimals,
            stage_count: Track::Decimals.stage_count(),
            prerequisites: vec![
                Prerequisite {
                    track: Track::Addition,
                    min_stage_index: 7,
                },
                Prerequisite {
                    track: Track::Subtraction,
                    min_stage_index: 7,
                },
                Prerequisite {
                    track: Track::Multiplication,
                    min_stage_index: 6,
                },
                Prerequisite {
                    track: Track::Division,
                    min_stage_index: 3,
                },
            ],
            stages: catalog_stages_for_track(Track::Decimals),
        },
        TrackInfo {
            track: Track::Percent,
            stage_count: Track::Percent.stage_count(),
            prerequisites: vec![
                Prerequisite {
                    track: Track::Decimals,
                    min_stage_index: 3,
                },
                Prerequisite {
                    track: Track::Fractions,
                    min_stage_index: 3,
                },
                Prerequisite {
                    track: Track::Multiplication,
                    min_stage_index: 6,
                },
                Prerequisite {
                    track: Track::Division,
                    min_stage_index: 3,
                },
            ],
            stages: catalog_stages_for_track(Track::Percent),
        },
        TrackInfo {
            track: Track::Powers,
            stage_count: Track::Powers.stage_count(),
            prerequisites: vec![
                Prerequisite {
                    track: Track::Multiplication,
                    min_stage_index: 6,
                },
                Prerequisite {
                    track: Track::Division,
                    min_stage_index: 3,
                },
            ],
            stages: catalog_stages_for_track(Track::Powers),
        },
    ]
}

/// Retorna a posição canônica de uma trilha no catálogo unificado.
pub fn track_catalog_order(track: Track) -> usize {
    track_catalog()
        .iter()
        .position(|info| info.track == track)
        .unwrap_or(usize::MAX)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageInfo {
    pub id: StageId,
    pub index: u8,
    pub is_first: bool,
    pub is_last: bool,
    pub initial_goal_seconds: u32,
    pub floor_goal_seconds: u32,
    #[serde(default)]
    pub print_style: PrintStyle,
    #[serde(default = "default_questions_per_page")]
    pub questions_per_page: u8,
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
        (Track::Factors, 1..=3) => 12,
        (Track::Factors, 4) => 20,
        (Track::Factors, 5) => 12,
        (Track::Factors, 6) => 20,
        (Track::Factors, 7..=8) => 35,
        (Track::Fractions, 1) => 12,
        (Track::Fractions, 2..=9) => 20,
        (Track::Fractions, 10..=16) => 35,
        (Track::Decimals, 1..=2) => 12,
        (Track::Decimals, 3..=7) => 20,
        (Track::Decimals, 8..=9) => 35,
        (Track::Decimals, 10..=12) => 20,
        (Track::Decimals, 13..=16) => 35,
        (Track::Percent, 1..=2) => 12,
        (Track::Percent, 3..=4) => 20,
        (Track::Percent, 5) => 12,
        (Track::Percent, 6..=8) => 20,
        (Track::Percent, 9..=15) => 35,
        (Track::Powers, 1..=5) => 12,
        (Track::Powers, 6) => 20,
        (Track::Powers, 7..=8) => 12,
        (Track::Powers, 9) => 20,
        (Track::Powers, 10..=12) => 35,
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
        print_style: stage_print_style(stage),
        questions_per_page: stage_questions_per_page(stage),
    })
}

pub const DEFAULT_PACE_PERCENT: u32 = 100;
pub const ALLOWED_PACE_PERCENTS: [u32; 4] = [100, 125, 150, 200];

/// Valida o percentual de ritmo permitido (`100`, `125`, `150` ou `200`).
pub fn validate_pace_percent(pace_percent: u32) -> Result<u32> {
    if ALLOWED_PACE_PERCENTS.contains(&pace_percent) {
        Ok(pace_percent)
    } else {
        Err(CoreError::Validation(format!(
            "Ritmo de tempo inválido: {pace_percent}%. Valores aceitos: 100, 125, 150 ou 200."
        )))
    }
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

/// Retorna a meta de tempo efetiva por questão ajustada pelo ritmo do aluno:
/// `ceil(goal_seconds(stage, tightened) * pace_percent / 100)` em aritmética inteira exata.
pub fn scaled_goal_seconds(stage: &StageId, tightened: bool, pace_percent: u32) -> Result<u32> {
    validate_pace_percent(pace_percent)?;
    let base = goal_seconds(stage, tightened)?;
    let scaled = (u64::from(base) * u64::from(pace_percent)).div_ceil(100);
    u32::try_from(scaled)
        .map_err(|_| CoreError::Internal("Overflow ao calcular meta de tempo.".to_string()))
}
