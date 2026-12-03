pub mod domain;
pub mod engine;
pub mod error;
pub mod levels;
pub mod progress;
pub mod services;
pub mod store;

#[cfg(any(test, feature = "test-utils"))]
pub mod testing;

pub use domain::{
    AnswerKind, AppStatus, AttemptRecord, AuditLogEntry, BlockOrigin, BlockResultRecord,
    CreateAuditLogInput, CreateStudentInput, ReviewItem, Setting, StartedBlock, StartedQuestion,
    Student, StudentProgressOverview, StudentProgressRecord, SubmittedAnswerInput, SubmittedBlock,
    TrackProgressSummary, UpdateStudentInput,
};
pub use engine::{check_answer, generate_block, Answer, Question, StageId, Track, ENGINE_VERSION};
pub use error::{CoreError, Result};
pub use levels::{
    first_stage, goal_seconds, last_stage, next_stage, previous_stage, stage_info, StageInfo,
};
pub use progress::{
    evaluate_block, evaluate_fixed_placement, AdaptivePlacement, BlockEvaluation, BlockInput,
    Outcome, PlacementResult, ProgressState, StageSample,
};
pub use services::block::{
    rounded_total_seconds_from_ms, MAX_PENDING_BLOCKS, MAX_QUESTION_ELAPSED_MS, SCREEN_BLOCK_SIZE,
};
pub use services::seed::{FixedSeedSource, SeedSource};
pub use services::{CoreServices, SETTING_THEME_PREFERENCE};
pub use store::{
    run_in_tx, AuditStore, BlockStore, ProgressStore, SettingStore, StoreBundle, StudentStore,
    TransactionManager, TransactionPolicy, TxStoreBundle,
};
