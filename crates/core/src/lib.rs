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
    AnswerKey, AnswerKeyItem, AnswerKind, AppStatus, AttemptRecord, AuditLogEntry, BackupCandidate,
    BackupInfo, BackupResult, BackupStatus, BackupValidationReason, BlockOrigin, BlockResultRecord,
    CreateAuditLogInput, CreateStudentInput, DailyPlan, DailyPlanTrack, GradeAnswerItem,
    GradeMarkItem, GradeSubmission, GradedWorksheetResult, PlacementQuestion, PlacementStep,
    PrintableQuestion, PrintableWorksheet, RestoreNotice, RestoreOutcome, RestoreStaged,
    ReviewItem, SessionOrigin, SessionRecord, Setting, SnapshotAnswer, StartedBlock,
    StartedQuestion, StorageInfo, Student, StudentProgressOverview, StudentProgressRecord,
    SubmittedAnswerInput, SubmittedBlock, TrackProgressSummary, UpdateStudentInput, WorksheetKind,
    WorksheetRecord, WorksheetReviewItem, WorksheetSnapshot, WorksheetSnapshotItem,
    WorksheetStatus, WorksheetSummary,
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
pub use services::backup::{
    BACKUP_REMINDER_DAYS, MAX_PENDING_RESTORE_TOKENS, SETTING_LAST_BACKUP_AT,
    SETTING_LAST_RESTORE_AT, SETTING_RESTORE_OUTCOME_PENDING_NOTICE,
};
pub use services::block::{
    rounded_total_seconds_from_ms, MAX_PENDING_BLOCKS, MAX_QUESTION_ELAPSED_MS, SCREEN_BLOCK_SIZE,
};
pub use services::clock::{
    format_utc_rfc3339, local_day_from_rfc3339, local_day_from_unix, validate_tz_offset, Clock,
    FixedClock, SystemClock, MAX_TZ_OFFSET_MINUTES, MIN_TZ_OFFSET_MINUTES,
};
pub use services::daily::{DEFAULT_DAILY_BLOCK_COUNT, SETTING_DAILY_BLOCK_COUNT};
pub use services::placement::MAX_PENDING_PLACEMENTS;
pub use services::seed::{FixedSeedSource, SeedSource};
pub use services::students::{
    validate_birth_year, validate_student_name, SETTING_CURRENT_STUDENT_ID, STUDENT_BIRTH_YEAR_MAX,
    STUDENT_BIRTH_YEAR_MIN, STUDENT_NAME_MAX_CHARS, STUDENT_NAME_MIN_CHARS,
};
pub use services::worksheets::{
    format_short_code, WORKSHEET_MAX_BATCH_COUNT, WORKSHEET_MAX_TOTAL_SECONDS,
    WORKSHEET_MIN_BATCH_COUNT, WORKSHEET_MIN_TOTAL_SECONDS, WORKSHEET_PRACTICE_QUESTION_COUNT,
};
pub use services::{CoreServices, SETTING_THEME_PREFERENCE};
pub use store::{
    run_in_tx, AuditStore, BackupStore, BlockStore, ProgressStore, SessionStore, SettingStore,
    StoreBundle, StudentStore, TransactionManager, TransactionPolicy, TxStoreBundle,
    WorksheetStore,
};
