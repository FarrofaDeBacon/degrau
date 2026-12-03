export type Track = "addition" | "subtraction" | "multiplication" | "division";

export type Outcome = "advance" | "repeat" | "regress";

export type BlockOrigin = "screen" | "paper";

export type AnswerKind = "integer" | "quotient_remainder";

export interface AppStatus {
  app_version: string;
  database_ready: boolean;
  student_count: number;
  theme_preference: string | null;
}

export interface Setting {
  id: string;
  setting_key: string;
  setting_value: string;
  created_at: string;
  updated_at: string;
}

export interface SetSettingInput {
  key: string;
  value: string;
}

export interface Student {
  id: string;
  name: string;
  birth_year: number | null;
  active: boolean;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface CreateStudentInput {
  name: string;
  birth_year?: number | null;
}

export interface BlockResultRecord {
  id: string;
  student_id: string;
  track: Track;
  stage_id: string;
  origin: BlockOrigin;
  session_id: string | null;
  worksheet_id: string | null;
  seed: string;
  question_count: number;
  correct_count: number;
  total_seconds: number;
  avg_seconds_per_question: number;
  outcome: Outcome;
  engine_version: number;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface TrackProgressSummary {
  track: Track;
  current_stage: string;
  consecutive_approvals: number;
  time_goal_tightened: boolean;
  placed_by_placement: boolean;
  track_completed: boolean;
  last_block: BlockResultRecord | null;
}

export interface StudentProgressOverview {
  student_id: string;
  tracks: TrackProgressSummary[];
}

export interface StartedQuestion {
  position: number;
  prompt: string;
  answer_kind: AnswerKind;
}

export interface StartedBlock {
  block_id: string;
  stage_id: string;
  question_count: number;
  answer_formats: AnswerKind[];
  questions: StartedQuestion[];
}

export interface SubmittedAnswerInput {
  position: number;
  given_answer: string;
  elapsed_ms: number;
}

export interface ProgressState {
  track: Track;
  current_stage: string;
  consecutive_approvals: number;
  time_goal_tightened: boolean;
  placed_by_placement: boolean;
}

export interface BlockEvaluation {
  accuracy_percent: number;
  avg_millis_per_question: number;
  goal_seconds: number;
  outcome: Outcome;
  next_stage: string;
  track_completed: boolean;
  new_state: ProgressState;
}

export interface ReviewItem {
  position: number;
  prompt: string;
  expected_display: string;
  given_answer: string;
}

export interface SubmittedBlock {
  evaluation: BlockEvaluation;
  review: ReviewItem[];
}
