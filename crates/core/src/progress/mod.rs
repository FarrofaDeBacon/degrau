//! Regras puras de progressão por maestria e nivelamento (tela e papel).

pub mod evaluation;
pub mod placement;

pub use evaluation::{
    evaluate_block, evaluate_block_with_pace, BlockEvaluation, BlockInput, Outcome, ProgressState,
    CONSECUTIVE_APPROVALS_TO_TIGHTEN,
};
pub use placement::{
    evaluate_fixed_placement, AdaptivePlacement, PlacementResult, StageSample,
    ADAPTIVE_MASTERY_STREAK, ADAPTIVE_MAX_QUESTIONS_PER_STAGE, ADAPTIVE_STOP_ERROR_STREAK,
    FIXED_QUESTIONS_PER_STAGE, FIXED_STOP_MAX_CORRECT,
};
