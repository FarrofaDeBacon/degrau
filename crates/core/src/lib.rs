pub mod domain;
pub mod engine;
pub mod error;
pub mod levels;
pub mod print;
pub mod progress;
pub mod services;
pub mod store;

#[cfg(any(test, feature = "test-utils"))]
pub mod testing;

pub use domain::{
    AnswerKey, AnswerKeyItem, AnswerKind, AppStatus, AttemptRecord, AttemptReportRow,
    AuditLogEntry, BackupCandidate, BackupInfo, BackupResult, BackupStatus, BackupValidationReason,
    BlockDetailAttempt, BlockHistoryItem, BlockHistoryPage, BlockHistoryRow, BlockOrigin,
    BlockResultRecord, CommonErrorsReport, CreateAuditLogInput, CreateStudentInput,
    DailyActivityDay, DailyPlan, DailyPlanTrack, ErrorTagStat, ExportedPdfFile, GradeAnswerItem,
    GradeMarkItem, GradeSubmission, GradedWorksheetResult, LatestPlacementRef, MissedPromptStat,
    PanelStatus, PanelStudent, PanelUnlockResult, PaperPlan, PaperPlanSource, PaperPlanTrack,
    PdfExportKind, PdfExportResult, PendingTodayWorksheet, PinResetResult, PinSetupResult,
    PlacementItemStatus, PlacementQuestion, PlacementResultDetail, PlacementResultItem,
    PlacementStageSummary, PlacementStep, PrepareTodaySheetsResult, PrintableQuestion,
    PrintableWorksheet, RestoreNotice, RestoreOutcome, RestoreStaged, ReviewItem, SessionOrigin,
    SessionRecord, Setting, SnapshotAnswer, StartedBlock, StartedQuestion, StorageInfo,
    StoredPlacementGrading, StoredPlacementGradingItem, StreakSummary, Student,
    StudentOverviewReport, StudentProgressOverview, StudentProgressRecord, SubmittedAnswerInput,
    SubmittedBlock, SupportInfo, TrackOverviewItem, TrackProgressSummary, TrackStatusItem,
    TrackUnlockReason, UpdateStudentInput, WorksheetKind, WorksheetRecord, WorksheetReviewItem,
    WorksheetSnapshot, WorksheetSnapshotItem, WorksheetStatus, WorksheetSummary,
};
pub use engine::{
    canonical, canonical_decimal, check_answer, check_answer_detailed, format_decimal_units,
    generate_block, Answer, AnswerVerdict, IncorrectReason, Question, QuestionLayout, StageId,
    Track, ENGINE_VERSION,
};
pub use error::{CoreError, Result};
pub use levels::{
    first_stage, goal_seconds, last_stage, next_stage, previous_stage, scaled_goal_seconds,
    stage_aligns_decimal_comma, stage_info, stage_print_style, stage_questions_per_page,
    track_catalog, track_catalog_order, validate_pace_percent, Prerequisite, PrintStyle,
    StageCatalogEntry, StageInfo, TrackInfo, ALLOWED_PACE_PERCENTS, DEFAULT_PACE_PERCENT,
    DEFAULT_QUESTIONS_PER_PAGE,
};
pub use print::{print_parts, PrintParts};
pub use progress::{
    evaluate_block, evaluate_block_with_pace, evaluate_fixed_placement, AdaptivePlacement,
    BlockEvaluation, BlockInput, Outcome, PlacementResult, ProgressState, StageSample,
};
pub use services::backup::{
    BACKUP_REMINDER_DAYS, MAX_PENDING_RESTORE_TOKENS, SETTING_LAST_BACKUP_AT,
    SETTING_LAST_RESTORE_AT, SETTING_RESTORE_OUTCOME_PENDING_NOTICE,
};
pub use services::block::{
    rounded_total_seconds_from_ms, MAX_PENDING_BLOCKS, MAX_QUESTION_ELAPSED_MS, SCREEN_BLOCK_SIZE,
};
pub use services::catalog::{
    intro_seen_setting_key, track_unlock_setting_key, SETTING_INTRO_SEEN_PREFIX,
    SETTING_TRACK_UNLOCK_PREFIX,
};
pub use services::clock::{
    format_utc_rfc3339, local_day_from_rfc3339, local_day_from_unix, validate_tz_offset, Clock,
    FixedClock, SystemClock, MAX_TZ_OFFSET_MINUTES, MIN_TZ_OFFSET_MINUTES,
};
pub use services::daily::{
    allocate_auto_paper_sheets, count_allocated_sheets, AutoTrackAllocationInput,
    DAILY_BLOCK_COUNT_MAX, DAILY_BLOCK_COUNT_MIN, DEFAULT_DAILY_BLOCK_COUNT,
    SETTING_DAILY_BLOCK_COUNT,
};
pub use services::panel::{
    generate_recovery_code, lockout_duration_and_level, normalize_recovery_code,
    student_pace_setting_key, validate_pin, Argon2PinHasher, PinHasher, ARGON2_PROD_M_COST_KIB,
    ARGON2_PROD_P_COST, ARGON2_PROD_T_COST, PARENT_SESSION_IDLE_TIMEOUT_SECONDS, PIN_MAX_DIGITS,
    PIN_MIN_DIGITS, RECOVERY_ALPHABET, RECOVERY_CODE_LENGTH, SETTING_PARENT_PIN_FAILURES,
    SETTING_PARENT_PIN_HASH, SETTING_PARENT_PIN_LOCKED_UNTIL, SETTING_PARENT_RECOVERY_HASH,
    SETTING_STUDENT_PACE_PREFIX,
};
pub use services::placement::MAX_PENDING_PLACEMENTS;
pub use services::reports::{
    ALLOWED_REPORT_RANGES, MAX_BLOCK_HISTORY_LIMIT, MAX_TOP_ERROR_TAGS, MAX_TOP_MISSED_PROMPTS,
    OTHER_ERROR_TAG,
};
pub use services::seed::{FixedSeedSource, SeedSource};
pub use services::students::{
    validate_birth_year, validate_student_name, SETTING_CURRENT_STUDENT_ID, STUDENT_BIRTH_YEAR_MAX,
    STUDENT_BIRTH_YEAR_MIN, STUDENT_NAME_MAX_CHARS, STUDENT_NAME_MIN_CHARS,
};
pub use services::worksheets::{
    compute_worksheet_target_seconds, format_short_code, pdf_file_name,
    placement_grading_setting_key, sheets_per_day_setting_key, target_minutes_from_seconds,
    MAX_SHEETS_PER_DAY_OVERRIDE, SETTING_PDF_EXPORT_DIR, SETTING_PLACEMENT_GRADING_PREFIX,
    SETTING_SHEETS_PER_DAY_PREFIX, WORKSHEET_MAX_BATCH_COUNT, WORKSHEET_MAX_TOTAL_SECONDS,
    WORKSHEET_MIN_BATCH_COUNT, WORKSHEET_MIN_TOTAL_SECONDS, WORKSHEET_PRACTICE_QUESTION_COUNT,
};
pub use services::{CoreServices, SETTING_THEME_PREFERENCE};
pub use store::{
    run_in_tx, AuditStore, BackupStore, BlockStore, ProgressStore, ReportStore, SessionStore,
    SettingStore, StoreBundle, StudentStore, TransactionManager, TransactionPolicy, TxStoreBundle,
    WorksheetStore,
};
