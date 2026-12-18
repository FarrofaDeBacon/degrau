use crate::engine::{Answer, IncorrectReason, QuestionLayout, StageId, Track};
use crate::error::{CoreError, Result};
use crate::levels::{Prerequisite, PrintStyle, DEFAULT_QUESTIONS_PER_PAGE};
use crate::print::PrintParts;

const fn default_questions_per_page() -> u8 {
    DEFAULT_QUESTIONS_PER_PAGE
}
use crate::progress::{BlockEvaluation, Outcome, PlacementResult, ProgressState};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrackUnlockReason {
    PrerequisiteMet,
    HasProgress,
    ParentUnlocked,
    Locked,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackStatusItem {
    pub track: Track,
    pub unlocked: bool,
    pub reason: TrackUnlockReason,
    pub missing: Vec<Prerequisite>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Student {
    pub id: String,
    pub name: String,
    pub birth_year: Option<i32>,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateStudentInput {
    pub name: String,
    pub birth_year: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateStudentInput {
    pub name: String,
    pub birth_year: Option<i32>,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Setting {
    pub id: String,
    pub setting_key: String,
    pub setting_value: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditLogEntry {
    pub id: String,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateAuditLogInput {
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppStatus {
    pub app_version: String,
    pub database_ready: bool,
    pub student_count: u64,
    pub theme_preference: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BlockOrigin {
    Screen,
    Paper,
}

impl BlockOrigin {
    pub const fn as_str(self) -> &'static str {
        match self {
            BlockOrigin::Screen => "screen",
            BlockOrigin::Paper => "paper",
        }
    }
}

impl fmt::Display for BlockOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BlockOrigin {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "screen" => Ok(BlockOrigin::Screen),
            "paper" => Ok(BlockOrigin::Paper),
            _ => Err(CoreError::Validation(format!(
                "Origem de bloco desconhecida: '{s}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StudentProgressRecord {
    pub id: String,
    pub student_id: String,
    pub track: Track,
    pub current_stage_id: StageId,
    pub consecutive_approvals: u32,
    pub time_goal_tightened: bool,
    pub placed_by_placement: bool,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

impl StudentProgressRecord {
    pub fn to_progress_state(&self) -> ProgressState {
        ProgressState {
            track: self.track,
            current_stage: self.current_stage_id.clone(),
            consecutive_approvals: self.consecutive_approvals,
            time_goal_tightened: self.time_goal_tightened,
            placed_by_placement: self.placed_by_placement,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockResultRecord {
    pub id: String,
    pub student_id: String,
    pub track: Track,
    pub stage_id: StageId,
    pub origin: BlockOrigin,
    pub session_id: Option<String>,
    pub worksheet_id: Option<String>,
    pub seed: String,
    pub question_count: u32,
    pub correct_count: u32,
    pub total_seconds: u32,
    pub avg_seconds_per_question: u32,
    pub outcome: Outcome,
    pub engine_version: u32,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AttemptRecord {
    pub id: String,
    pub block_result_id: String,
    pub student_id: String,
    pub stage_id: StageId,
    pub origin: BlockOrigin,
    pub position: u32,
    pub prompt: String,
    pub expected_answer: String,
    pub given_answer: Option<String>,
    pub is_correct: bool,
    pub elapsed_ms: Option<u32>,
    pub error_tag: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AnswerKind {
    Integer,
    QuotientRemainder,
    Fraction,
    Mixed,
    Decimal,
}

/// Questão enviada à UI no início do bloco.
/// Nunca expõe gabarito (`answer`) nem etiquetas de erro (`error_tags`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartedQuestion {
    pub position: u32,
    pub prompt: String,
    pub answer_kind: AnswerKind,
    #[serde(default)]
    pub layout: QuestionLayout,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartedBlock {
    pub block_id: String,
    pub stage_id: StageId,
    pub question_count: u32,
    pub answer_formats: Vec<AnswerKind>,
    #[serde(default)]
    pub stage_intro_seen: bool,
    pub questions: Vec<StartedQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubmittedAnswerInput {
    pub position: u32,
    pub given_answer: String,
    pub elapsed_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewItem {
    pub position: u32,
    pub prompt: String,
    pub expected_display: String,
    pub given_answer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<IncorrectReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubmittedBlock {
    pub evaluation: BlockEvaluation,
    pub review: Vec<ReviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LatestPlacementRef {
    pub worksheet_id: String,
    pub graded_at: String,
    pub details_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackProgressSummary {
    pub track: Track,
    pub current_stage: StageId,
    pub consecutive_approvals: u32,
    pub time_goal_tightened: bool,
    pub placed_by_placement: bool,
    pub track_completed: bool,
    #[serde(default = "default_true")]
    pub unlocked: bool,
    #[serde(default)]
    pub stage_intro_seen: bool,
    pub last_block: Option<BlockResultRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_placement: Option<LatestPlacementRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StudentProgressOverview {
    pub student_id: String,
    pub tracks: Vec<TrackProgressSummary>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionOrigin {
    Screen,
    Paper,
    Mixed,
}

impl SessionOrigin {
    pub const fn as_str(self) -> &'static str {
        match self {
            SessionOrigin::Screen => "screen",
            SessionOrigin::Paper => "paper",
            SessionOrigin::Mixed => "mixed",
        }
    }
}

impl fmt::Display for SessionOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SessionOrigin {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "screen" => Ok(SessionOrigin::Screen),
            "paper" => Ok(SessionOrigin::Paper),
            "mixed" => Ok(SessionOrigin::Mixed),
            _ => Err(CoreError::Validation(format!(
                "Origem de sessão desconhecida: '{s}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionRecord {
    pub id: String,
    pub student_id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub origin: SessionOrigin,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

/// Pergunta enviada à UI durante o nivelamento adaptativo.
/// Nunca expõe etapa (`stage_id`), gabarito (`answer`) nem etiquetas (`error_tags`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlacementQuestion {
    pub prompt: String,
    pub answer_kind: AnswerKind,
    #[serde(default)]
    pub layout: QuestionLayout,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PlacementStep {
    InProgress {
        placement_id: String,
        question: PlacementQuestion,
        question_number: u32,
    },
    Finished {
        result: PlacementResult,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyPlanTrack {
    pub track: Track,
    pub current_stage: StageId,
    pub has_progress: bool,
    pub track_completed: bool,
    #[serde(default = "default_true")]
    pub unlocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyPlan {
    pub local_day: i64,
    pub planned_blocks: u32,
    pub completed_blocks: u32,
    pub session_completed: bool,
    pub next_track: Option<Track>,
    pub streak_days: u32,
    pub practiced_today: bool,
    pub tracks: Vec<DailyPlanTrack>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorksheetKind {
    Practice,
    Placement,
}

impl WorksheetKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            WorksheetKind::Practice => "practice",
            WorksheetKind::Placement => "placement",
        }
    }
}

impl fmt::Display for WorksheetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for WorksheetKind {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "practice" => Ok(WorksheetKind::Practice),
            "placement" => Ok(WorksheetKind::Placement),
            _ => Err(CoreError::Validation(format!(
                "Tipo de folha desconhecido: '{s}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorksheetStatus {
    Pending,
    Graded,
}

impl WorksheetStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            WorksheetStatus::Pending => "pending",
            WorksheetStatus::Graded => "graded",
        }
    }
}

impl fmt::Display for WorksheetStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for WorksheetStatus {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "pending" => Ok(WorksheetStatus::Pending),
            "graded" => Ok(WorksheetStatus::Graded),
            _ => Err(CoreError::Validation(format!(
                "Status de folha desconhecido: '{s}'"
            ))),
        }
    }
}

/// Formato canônico de resposta dentro do snapshot `items_json` (docs/02-modelo-dados.md / ADR-0011).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SnapshotAnswer {
    Integer {
        value: i64,
    },
    QuotientRemainder {
        quotient: i64,
        remainder: i64,
    },
    Fraction {
        numerator: i64,
        denominator: i64,
    },
    Mixed {
        whole: i64,
        numerator: i64,
        denominator: i64,
    },
    Decimal {
        units: i64,
        scale: u8,
    },
}

impl SnapshotAnswer {
    pub fn from_engine_answer(answer: &Answer) -> Self {
        match answer {
            Answer::Integer(value) => Self::Integer { value: *value },
            Answer::QuotientRemainder {
                quotient,
                remainder,
            } => Self::QuotientRemainder {
                quotient: *quotient,
                remainder: *remainder,
            },
            Answer::Fraction {
                numerator,
                denominator,
            } => Self::Fraction {
                numerator: *numerator,
                denominator: *denominator,
            },
            Answer::Mixed {
                whole,
                numerator,
                denominator,
            } => Self::Mixed {
                whole: *whole,
                numerator: *numerator,
                denominator: *denominator,
            },
            Answer::Decimal { units, scale } => Self::Decimal {
                units: *units,
                scale: *scale,
            },
        }
    }

    pub fn to_engine_answer(&self) -> Answer {
        match self {
            Self::Integer { value } => Answer::Integer(*value),
            Self::QuotientRemainder {
                quotient,
                remainder,
            } => Answer::QuotientRemainder {
                quotient: *quotient,
                remainder: *remainder,
            },
            Self::Fraction {
                numerator,
                denominator,
            } => Answer::Fraction {
                numerator: *numerator,
                denominator: *denominator,
            },
            Self::Mixed {
                whole,
                numerator,
                denominator,
            } => Answer::Mixed {
                whole: *whole,
                numerator: *numerator,
                denominator: *denominator,
            },
            Self::Decimal { units, scale } => Answer::Decimal {
                units: *units,
                scale: *scale,
            },
        }
    }

    pub const fn answer_kind(&self) -> AnswerKind {
        match self {
            Self::Integer { .. } => AnswerKind::Integer,
            Self::QuotientRemainder { .. } => AnswerKind::QuotientRemainder,
            Self::Fraction { .. } => AnswerKind::Fraction,
            Self::Mixed { .. } => AnswerKind::Mixed,
            Self::Decimal { .. } => AnswerKind::Decimal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorksheetSnapshotItem {
    pub position: u32,
    pub stage_id: StageId,
    pub prompt: String,
    pub answer: SnapshotAnswer,
    pub error_tags: Vec<String>,
    #[serde(default)]
    pub layout: QuestionLayout,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorksheetSnapshot {
    pub engine_version: u32,
    pub stage_id: Option<StageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_seconds: Option<u32>,
    pub items: Vec<WorksheetSnapshotItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorksheetRecord {
    pub id: String,
    pub short_code: String,
    pub student_id: String,
    pub track: Track,
    pub stage_id: Option<StageId>,
    pub kind: WorksheetKind,
    pub question_count: u32,
    pub seed: String,
    pub engine_version: u32,
    pub items_json: String,
    pub status: WorksheetStatus,
    pub printed_count: u32,
    pub graded_at: Option<String>,
    pub total_seconds: Option<u32>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

impl WorksheetRecord {
    pub fn to_summary(&self) -> WorksheetSummary {
        WorksheetSummary {
            worksheet_id: self.id.clone(),
            short_code: self.short_code.clone(),
            kind: self.kind,
            student_id: self.student_id.clone(),
            track: self.track,
            stage_id: self.stage_id.clone(),
            question_count: self.question_count,
            status: self.status,
            printed_count: self.printed_count,
            created_at: self.created_at.clone(),
            graded_at: self.graded_at.clone(),
        }
    }
}

/// Questão da folha impressa do aluno.
/// Nunca contém resposta, `expected_display`, `error_tags` nem `stage_id`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrintableQuestion {
    pub position: u32,
    pub prompt: String,
    pub answer_kind: AnswerKind,
    #[serde(default)]
    pub layout: QuestionLayout,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<PrintParts>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrintableWorksheet {
    pub worksheet_id: String,
    pub short_code: String,
    pub kind: WorksheetKind,
    pub student_name: String,
    pub track: Track,
    pub stage_id: Option<StageId>,
    pub created_at: String,
    pub question_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_minutes: Option<u32>,
    #[serde(default)]
    pub print_style: PrintStyle,
    #[serde(default = "default_questions_per_page")]
    pub questions_per_page: u8,
    pub questions: Vec<PrintableQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AnswerKeyItem {
    pub position: u32,
    pub stage_id: StageId,
    pub expected_display: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AnswerKey {
    pub worksheet_id: String,
    pub short_code: String,
    pub kind: WorksheetKind,
    pub stage_id: Option<StageId>,
    pub items: Vec<AnswerKeyItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorksheetSummary {
    pub worksheet_id: String,
    pub short_code: String,
    pub kind: WorksheetKind,
    pub student_id: String,
    pub track: Track,
    pub stage_id: Option<StageId>,
    pub question_count: u32,
    pub status: WorksheetStatus,
    pub printed_count: u32,
    pub created_at: String,
    pub graded_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GradeAnswerItem {
    pub position: u32,
    pub given_answer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GradeMarkItem {
    pub position: u32,
    pub correct: bool,
    #[serde(default)]
    pub not_done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum GradeSubmission {
    Answers { answers: Vec<GradeAnswerItem> },
    Marks { marks: Vec<GradeMarkItem> },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorksheetReviewItem {
    pub position: u32,
    pub prompt: String,
    pub expected_display: String,
    pub given_answer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<IncorrectReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GradedWorksheetResult {
    pub short_code: String,
    pub progress_applied: bool,
    pub evaluation: BlockEvaluation,
    pub review: Vec<WorksheetReviewItem>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlacementItemStatus {
    Correct,
    Wrong,
    NotDone,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredPlacementGradingItem {
    pub position: u32,
    pub status: PlacementItemStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given_answer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredPlacementGrading {
    pub mode: String,
    pub graded_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_seconds: Option<u32>,
    pub items: Vec<StoredPlacementGradingItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlacementStageSummary {
    pub stage_id: StageId,
    pub correct: u32,
    pub answered: u32,
    pub total: u32,
    pub mastered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlacementResultItem {
    pub position: u32,
    pub stage_id: StageId,
    pub prompt: String,
    pub expected_display: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given_answer: Option<String>,
    pub status: PlacementItemStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlacementResultDetail {
    pub worksheet_id: String,
    pub short_code: String,
    pub track: Track,
    pub graded_at: Option<String>,
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_seconds: Option<u32>,
    pub placed_stage: StageId,
    pub last_mastered: Option<StageId>,
    pub not_done_count: u32,
    pub stages: Vec<PlacementStageSummary>,
    pub items: Vec<PlacementResultItem>,
    pub details_available: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfExportKind {
    Sheet,
    AnswerKey,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportedPdfFile {
    pub file_name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PdfExportResult {
    pub folder: String,
    pub files: Vec<ExportedPdfFile>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackupValidationReason {
    NotSqlite,
    Corrupt,
    ForeignSchema,
    NewerThanApp,
    MissingTables,
}

impl BackupValidationReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            BackupValidationReason::NotSqlite => "not_sqlite",
            BackupValidationReason::Corrupt => "corrupt",
            BackupValidationReason::ForeignSchema => "foreign_schema",
            BackupValidationReason::NewerThanApp => "newer_than_app",
            BackupValidationReason::MissingTables => "missing_tables",
        }
    }

    pub const fn default_message(self) -> &'static str {
        match self {
            BackupValidationReason::NotSqlite => {
                "O arquivo selecionado não é um banco de dados SQLite válido do Degrau."
            }
            BackupValidationReason::Corrupt => {
                "O arquivo de backup está corrompido ou incompleto e não pode ser restaurado."
            }
            BackupValidationReason::ForeignSchema => {
                "O arquivo selecionado não pertence ao Degrau ou possui esquema incompatível."
            }
            BackupValidationReason::NewerThanApp => {
                "Este backup foi criado por uma versão mais nova do Degrau. Atualize o aplicativo antes de restaurar."
            }
            BackupValidationReason::MissingTables => {
                "O arquivo de backup está incompleto (faltam tabelas obrigatórias do Degrau)."
            }
        }
    }
}

impl fmt::Display for BackupValidationReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BackupValidationReason {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "not_sqlite" => Ok(BackupValidationReason::NotSqlite),
            "corrupt" => Ok(BackupValidationReason::Corrupt),
            "foreign_schema" => Ok(BackupValidationReason::ForeignSchema),
            "newer_than_app" => Ok(BackupValidationReason::NewerThanApp),
            "missing_tables" => Ok(BackupValidationReason::MissingTables),
            _ => Err(CoreError::Validation(format!(
                "Motivo de validação de backup desconhecido: '{s}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupInfo {
    pub schema_version: i64,
    pub students_count: u64,
    pub blocks_count: u64,
    pub worksheets_count: u64,
    pub last_activity_at: Option<String>,
    pub file_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupResult {
    pub file_name: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupCandidate {
    pub token: String,
    pub info: BackupInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RestoreStaged {
    pub staged: bool,
    pub requires_reopen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum RestoreOutcome {
    Applied,
    Discarded { reason: BackupValidationReason },
    NothingPending,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RestoreNotice {
    Applied,
    Discarded { reason: BackupValidationReason },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupStatus {
    pub last_backup_at: Option<String>,
    pub days_since_backup: Option<u64>,
    pub reminder_due: bool,
    pub restore_outcome_pending_notice: Option<RestoreNotice>,
}

fn default_build_channel() -> String {
    "test".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StorageInfo {
    pub db_path: String,
    pub log_dir: String,
    pub db_size_bytes: u64,
    pub schema_version: i64,
    pub app_version: String,
    #[serde(default = "default_build_channel")]
    pub channel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SupportInfo {
    pub app_version: String,
    pub schema_version: i64,
    pub os_info: String,
    pub webview_version: Option<String>,
    pub active_students_count: u64,
    pub blocks_count: u64,
    pub pending_worksheets_count: u64,
    pub graded_worksheets_count: u64,
    pub last_backup_at: Option<String>,
    pub log_dir: String,
    pub formatted_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PanelStatus {
    pub pin_configured: bool,
    pub locked_until_seconds_remaining: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PinSetupResult {
    pub recovery_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PanelUnlockResult {
    pub token: String,
    pub idle_timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PinResetResult {
    pub recovery_code: String,
    pub token: String,
    pub idle_timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PanelStudent {
    pub id: String,
    pub name: String,
    pub birth_year: Option<i32>,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackOverviewItem {
    pub track: Track,
    pub current_stage: StageId,
    pub stage_index: u32,
    pub total_stages: u32,
    pub track_completed: bool,
    pub blocks_in_range: u64,
    pub accuracy_percent: Option<u32>,
    pub advance_count: u64,
    pub repeat_count: u64,
    pub regress_count: u64,
    pub last_activity_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_placement: Option<LatestPlacementRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StudentOverviewReport {
    pub student_id: String,
    pub range_days: u32,
    pub tracks: Vec<TrackOverviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyActivityDay {
    pub local_day: i64,
    pub blocks_count: u64,
    pub questions_count: u64,
    pub correct_count: u64,
    pub total_seconds: u64,
    pub screen_blocks: u64,
    pub paper_blocks: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StreakSummary {
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ErrorTagStat {
    pub tag: String,
    pub count: u64,
    pub percent_of_errors: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissedPromptStat {
    pub prompt: String,
    pub wrong_count: u64,
    pub total_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommonErrorsReport {
    pub total_errors: u64,
    pub top_tags: Vec<ErrorTagStat>,
    pub top_missed_prompts: Vec<MissedPromptStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockHistoryItem {
    pub block_result_id: String,
    pub local_day: i64,
    pub track: Track,
    pub stage_id: StageId,
    pub origin: BlockOrigin,
    pub accuracy_percent: u32,
    pub avg_millis_per_question: u64,
    pub outcome: Outcome,
    pub short_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockHistoryPage {
    pub total: u64,
    pub items: Vec<BlockHistoryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockDetailAttempt {
    pub position: u32,
    pub prompt: String,
    pub expected_display: String,
    pub given_answer: Option<String>,
    pub is_correct: bool,
    pub elapsed_ms: Option<u32>,
}

/// Linha leve de bloco + short_code opcional para histórico paginado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockHistoryRow {
    pub block: BlockResultRecord,
    pub short_code: Option<String>,
}

/// Linha leve de tentativa para agregação de erros comuns sem carregar colunas desnecessárias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptReportRow {
    pub block_created_at: String,
    pub prompt: String,
    pub is_correct: bool,
    pub error_tag: Option<String>,
}

/// Origem da sugestão diária de folhas para uma trilha (ADR-0019).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperPlanSource {
    Auto,
    Parent,
}

/// Referência resumida de uma folha pendente gerada hoje na mesma trilha e etapa atual.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PendingTodayWorksheet {
    pub worksheet_id: String,
    pub short_code: String,
}

/// Plano de folhas do dia para uma trilha específica (ADR-0019).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaperPlanTrack {
    pub track: Track,
    pub unlocked: bool,
    pub has_progress: bool,
    pub track_completed: bool,
    pub current_stage: StageId,
    pub suggested_sheets: u32,
    pub source: PaperPlanSource,
    pub manual_sheets: Option<u32>,
    pub estimated_minutes_per_sheet: u32,
    pub pending_today: Vec<PendingTodayWorksheet>,
}

/// Plano diário completo de folhas para um aluno (ADR-0019).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaperPlan {
    pub local_day: i64,
    pub daily_block_count: u32,
    pub completed_blocks_today: u32,
    pub has_eligible_tracks: bool,
    pub tracks: Vec<PaperPlanTrack>,
}

/// Resultado da preparação de folhas do dia (reuso de pendentes + criação da diferença).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrepareTodaySheetsResult {
    pub worksheet_ids: Vec<String>,
}
