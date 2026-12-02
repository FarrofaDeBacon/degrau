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
    AppStatus, AuditLogEntry, CreateAuditLogInput, CreateStudentInput, Setting, Student,
    UpdateStudentInput,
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
pub use services::{CoreServices, SETTING_THEME_PREFERENCE};
pub use store::{
    run_in_tx, AuditStore, SettingStore, StoreBundle, StudentStore, TransactionManager,
    TransactionPolicy, TxStoreBundle,
};
