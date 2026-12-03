use crate::engine::{StageId, Track};
use crate::error::{CoreError, Result};
use crate::progress::{BlockEvaluation, Outcome, PlacementResult, ProgressState};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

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
}

/// Questão enviada à UI no início do bloco.
/// Nunca expõe gabarito (`answer`) nem etiquetas de erro (`error_tags`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartedQuestion {
    pub position: u32,
    pub prompt: String,
    pub answer_kind: AnswerKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartedBlock {
    pub block_id: String,
    pub stage_id: StageId,
    pub question_count: u32,
    pub answer_formats: Vec<AnswerKind>,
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
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubmittedBlock {
    pub evaluation: BlockEvaluation,
    pub review: Vec<ReviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackProgressSummary {
    pub track: Track,
    pub current_stage: StageId,
    pub consecutive_approvals: u32,
    pub time_goal_tightened: bool,
    pub placed_by_placement: bool,
    pub track_completed: bool,
    pub last_block: Option<BlockResultRecord>,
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
