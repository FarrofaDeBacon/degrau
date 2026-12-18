export type Track =
  | "addition"
  | "subtraction"
  | "multiplication"
  | "division"
  | "factors"
  | "fractions"
  | "decimals"
  | "percent"
  | "powers";

export type QuestionLayout = "equation" | "blank";

export type PrintStyle = "horizontal" | "stacked" | "long_division";

export interface StageCatalogEntry {
  stage_id: string;
  print_style: PrintStyle;
  questions_per_page?: number;
}

export interface PrintParts {
  operator: string;
  operands: string[];
}

export interface Prerequisite {
  track: Track;
  min_stage_index: number;
}

export interface TrackInfo {
  track: Track;
  stage_count: number;
  prerequisites: Prerequisite[];
  stages?: StageCatalogEntry[];
}

export type TrackUnlockReason =
  "prerequisite_met" | "has_progress" | "parent_unlocked" | "locked";

export interface TrackStatusItem {
  track: Track;
  unlocked: boolean;
  reason: TrackUnlockReason;
  missing: Prerequisite[];
}

export const ALL_TRACKS: Track[] = [
  "addition",
  "subtraction",
  "multiplication",
  "division",
  "factors",
  "fractions",
  "decimals",
  "percent",
  "powers",
];

export const TRACK_STAGE_COUNTS: Record<Track, number> = {
  addition: 9,
  subtraction: 9,
  multiplication: 7,
  division: 5,
  factors: 8,
  fractions: 16,
  decimals: 16,
  percent: 15,
  powers: 12,
};

export function stagesForTrack(track: Track, stageCount?: number): string[] {
  const count = stageCount ?? TRACK_STAGE_COUNTS[track];
  return Array.from(
    { length: count },
    (_, i) => `${track}.${String(i + 1).padStart(2, "0")}`,
  );
}

export type WorksheetKind = "practice" | "placement";

export type WorksheetStatus = "pending" | "graded";

export interface WorksheetSummary {
  worksheet_id: string;
  short_code: string;
  kind: WorksheetKind;
  student_id: string;
  track: Track;
  stage_id: string | null;
  question_count: number;
  status: WorksheetStatus;
  printed_count: number;
  created_at: string;
  graded_at: string | null;
}

export interface PrintableQuestion {
  position: number;
  prompt: string;
  answer_kind: AnswerKind;
  layout?: QuestionLayout;
  parts?: PrintParts | null;
}

export interface PrintableWorksheet {
  worksheet_id: string;
  short_code: string;
  kind: WorksheetKind;
  student_name: string;
  track: Track;
  stage_id: string | null;
  created_at: string;
  question_count: number;
  target_minutes?: number | null;
  print_style?: PrintStyle;
  questions_per_page?: number;
  questions: PrintableQuestion[];
}

export interface AnswerKeyItem {
  position: number;
  stage_id: string;
  expected_display: string;
}

export interface AnswerKey {
  worksheet_id: string;
  short_code: string;
  kind: WorksheetKind;
  stage_id: string | null;
  items: AnswerKeyItem[];
}

export interface GradeAnswerItem {
  position: number;
  given_answer: string;
}

export interface GradeMarkItem {
  position: number;
  correct: boolean;
  not_done?: boolean;
}

export type GradeSubmission =
  | { mode: "answers"; answers: GradeAnswerItem[] }
  | { mode: "marks"; marks: GradeMarkItem[] };

export type IncorrectReason = "wrong" | "not_simplified" | "wrong_format";

export interface WorksheetReviewItem {
  position: number;
  prompt: string;
  expected_display: string;
  given_answer: string | null;
  reason?: IncorrectReason | null;
}

export interface GradedWorksheetResult {
  short_code: string;
  progress_applied: boolean;
  evaluation: BlockEvaluation;
  review: WorksheetReviewItem[];
}

export interface LatestPlacementRef {
  worksheet_id: string;
  short_code: string;
  graded_at: string;
  details_available: boolean;
}

export type PlacementItemStatus = "correct" | "wrong" | "not_done";

export interface PlacementStageSummary {
  stage_id: string;
  correct: number;
  answered: number;
  total: number;
  mastered: boolean;
}

export interface PlacementResultItem {
  position: number;
  stage_id: string;
  prompt: string;
  expected_display: string;
  given_answer?: string | null;
  status: PlacementItemStatus;
}

export interface PlacementResultDetail {
  worksheet_id: string;
  short_code: string;
  track: Track;
  graded_at: string | null;
  mode: string | null;
  total_seconds?: number | null;
  placed_stage: string;
  last_mastered: string | null;
  not_done_count: number;
  stages: PlacementStageSummary[];
  items: PlacementResultItem[];
  details_available: boolean;
}

export type PdfExportKind = "sheet" | "answer_key";

export interface ExportedPdfFile {
  file_name: string;
  size_bytes: number;
}

export interface PdfExportResult {
  folder: string;
  files: ExportedPdfFile[];
}

export function isPdfExportUnsupportedError(err: unknown): boolean {
  const text = err instanceof Error ? err.message : String(err);
  return text.includes("[pdf:pdf_export_unsupported]");
}

export type Outcome = "advance" | "repeat" | "regress";

export type BlockOrigin = "screen" | "paper";

export type AnswerKind =
  "integer" | "quotient_remainder" | "fraction" | "mixed" | "decimal";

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

export interface UpdateStudentInput {
  id: string;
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
  unlocked?: boolean;
  stage_intro_seen?: boolean;
  last_block: BlockResultRecord | null;
  latest_placement?: LatestPlacementRef | null;
}

export interface StudentProgressOverview {
  student_id: string;
  tracks: TrackProgressSummary[];
}

export interface StartedQuestion {
  position: number;
  prompt: string;
  answer_kind: AnswerKind;
  layout?: QuestionLayout;
}

export interface StartedBlock {
  block_id: string;
  stage_id: string;
  question_count: number;
  answer_formats: AnswerKind[];
  stage_intro_seen?: boolean;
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
  reason?: IncorrectReason | null;
}

export interface SubmittedBlock {
  evaluation: BlockEvaluation;
  review: ReviewItem[];
}

export interface PlacementQuestion {
  prompt: string;
  answer_kind: AnswerKind;
  layout?: QuestionLayout;
}

export interface PlacementResult {
  track: Track;
  placed_stage: string;
  last_mastered: string | null;
  questions_asked: number;
}

export type PlacementStep =
  | {
      status: "in_progress";
      placement_id: string;
      question: PlacementQuestion;
      question_number: number;
    }
  | {
      status: "finished";
      result: PlacementResult;
    };

export interface DailyPlanTrack {
  track: Track;
  current_stage: string;
  has_progress: boolean;
  track_completed: boolean;
  unlocked?: boolean;
}

export interface DailyPlan {
  local_day: number;
  planned_blocks: number;
  completed_blocks: number;
  session_completed: boolean;
  next_track: Track | null;
  streak_days: number;
  practiced_today: boolean;
  tracks: DailyPlanTrack[];
}

export type PaperPlanSource = "auto" | "parent";

export interface PendingTodayWorksheet {
  worksheet_id: string;
  short_code: string;
}

export interface PaperPlanTrack {
  track: Track;
  unlocked: boolean;
  has_progress: boolean;
  track_completed: boolean;
  current_stage: string;
  suggested_sheets: number;
  source: PaperPlanSource;
  manual_sheets: number | null;
  estimated_minutes_per_sheet: number;
  pending_today: PendingTodayWorksheet[];
}

export interface PaperPlan {
  local_day: number;
  daily_block_count: number;
  completed_blocks_today: number;
  has_eligible_tracks: boolean;
  tracks: PaperPlanTrack[];
}

export interface PrepareTodaySheetsResult {
  worksheet_ids: string[];
}

export type BackupValidationReason =
  | "not_sqlite"
  | "corrupt"
  | "foreign_schema"
  | "newer_than_app"
  | "missing_tables";

export interface BackupInfo {
  schema_version: number;
  students_count: number;
  blocks_count: number;
  worksheets_count: number;
  last_activity_at: string | null;
  file_size_bytes: number;
}

export interface BackupResult {
  file_name: string;
  size_bytes: number;
  created_at: string;
}

export interface BackupCandidate {
  token: string;
  info: BackupInfo;
}

export interface RestoreStaged {
  staged: boolean;
  requires_reopen: boolean;
}

export type RestoreNotice =
  | { outcome: "applied" }
  | { outcome: "discarded"; reason: BackupValidationReason };

export interface BackupStatus {
  last_backup_at: string | null;
  days_since_backup: number | null;
  reminder_due: boolean;
  restore_outcome_pending_notice: RestoreNotice | null;
}

export type BuildChannel = "prod" | "test";

export interface StorageInfo {
  db_path: string;
  log_dir: string;
  db_size_bytes: number;
  schema_version: number;
  app_version: string;
  channel?: BuildChannel;
}

export interface SupportInfo {
  app_version: string;
  schema_version: number;
  os_info: string;
  webview_version: string | null;
  active_students_count: number;
  blocks_count: number;
  pending_worksheets_count: number;
  graded_worksheets_count: number;
  last_backup_at: string | null;
  log_dir: string;
  formatted_text: string;
}

export type StudentPacePercent = 100 | 125 | 150 | 200;

export interface PanelStatus {
  pin_configured: boolean;
  locked_until_seconds_remaining: number;
}

export interface PinSetupResult {
  recovery_code: string;
}

export interface PanelUnlockResult {
  token: string;
  idle_timeout_seconds: number;
}

export interface PinResetResult {
  recovery_code: string;
  token: string;
  idle_timeout_seconds: number;
}

export interface PanelStudent {
  id: string;
  name: string;
  birth_year: number | null;
  archived: boolean;
}

export type ReportRangeDays = 7 | 30 | 90;

export interface TrackOverviewItem {
  track: Track;
  current_stage: string;
  stage_index: number;
  total_stages: number;
  track_completed: boolean;
  blocks_in_range: number;
  accuracy_percent: number | null;
  advance_count: number;
  repeat_count: number;
  regress_count: number;
  last_activity_day: number | null;
  latest_placement?: LatestPlacementRef | null;
}

export interface StudentOverviewReport {
  student_id: string;
  range_days: number;
  tracks: TrackOverviewItem[];
}

export interface DailyActivityDay {
  local_day: number;
  blocks_count: number;
  questions_count: number;
  correct_count: number;
  total_seconds: number;
  screen_blocks: number;
  paper_blocks: number;
}

export interface StreakSummary {
  current_streak_days: number;
  longest_streak_days: number;
}

export interface ErrorTagStat {
  tag: string;
  count: number;
  percent_of_errors: number;
}

export interface MissedPromptStat {
  prompt: string;
  wrong_count: number;
  total_count: number;
}

export interface CommonErrorsReport {
  total_errors: number;
  top_tags: ErrorTagStat[];
  top_missed_prompts: MissedPromptStat[];
}

export interface BlockHistoryItem {
  block_result_id: string;
  local_day: number;
  track: Track;
  stage_id: string;
  origin: BlockOrigin;
  accuracy_percent: number;
  avg_millis_per_question: number;
  outcome: Outcome;
  short_code: string | null;
}

export interface BlockHistoryPage {
  total: number;
  items: BlockHistoryItem[];
}

export interface BlockDetailAttempt {
  position: number;
  prompt: string;
  expected_display: string;
  given_answer: string | null;
  is_correct: boolean;
  elapsed_ms: number | null;
}

export class ParentSessionRequiredError extends Error {
  constructor(message?: string) {
    super(
      message ??
        "[panel:parent_session_required] Digite o PIN do Painel dos Pais para continuar.",
    );
    this.name = "ParentSessionRequiredError";
  }
}

export class PanelSessionExpiredError extends Error {
  constructor(message?: string) {
    super(
      message ??
        "[panel:parent_session_expired] A sessão do painel dos pais expirou. Digite o PIN novamente.",
    );
    this.name = "PanelSessionExpiredError";
  }
}

export class PanelLockedError extends Error {
  readonly remainingSeconds: number;

  constructor(remainingSeconds: number, message?: string) {
    super(
      message ??
        `[panel:locked:${remainingSeconds}] Muitas tentativas incorretas.`,
    );
    this.name = "PanelLockedError";
    this.remainingSeconds = remainingSeconds;
  }
}

export function isParentSessionRequiredError(err: unknown): boolean {
  if (err instanceof ParentSessionRequiredError) {
    return true;
  }
  const text = err instanceof Error ? err.message : String(err);
  return text.includes("[panel:parent_session_required]");
}

export function isPanelSessionExpiredError(err: unknown): boolean {
  if (err instanceof PanelSessionExpiredError) {
    return true;
  }
  const text = err instanceof Error ? err.message : String(err);
  return text.includes("[panel:parent_session_expired]");
}

export function isParentAuthError(err: unknown): boolean {
  return isParentSessionRequiredError(err) || isPanelSessionExpiredError(err);
}

export function extractPanelLockedSeconds(err: unknown): number | null {
  if (err instanceof PanelLockedError) {
    return err.remainingSeconds;
  }
  const text = err instanceof Error ? err.message : String(err);
  const match = text.match(/\[panel:locked:(\d+)\]/);
  if (match) {
    const secs = Number.parseInt(match[1], 10);
    if (Number.isFinite(secs) && secs > 0) {
      return secs;
    }
  }
  return null;
}

const VALID_BACKUP_REASONS: readonly BackupValidationReason[] = [
  "not_sqlite",
  "corrupt",
  "foreign_schema",
  "newer_than_app",
  "missing_tables",
];

export class BackupValidationError extends Error {
  readonly reason: BackupValidationReason;

  constructor(reason: BackupValidationReason, message?: string) {
    super(message ?? `[backup:${reason}]`);
    this.name = "BackupValidationError";
    this.reason = reason;
  }
}

export function extractBackupValidationReason(
  err: unknown,
): BackupValidationReason | null {
  if (err instanceof BackupValidationError) {
    return err.reason;
  }
  const text = err instanceof Error ? err.message : String(err);
  const match = text.match(/\[backup:([a-z_]+)\]/);
  if (match) {
    const candidate = match[1] as BackupValidationReason;
    if (VALID_BACKUP_REASONS.includes(candidate)) {
      return candidate;
    }
  }
  return null;
}

export class TrackLockedError extends Error {
  readonly track: Track;

  constructor(track: Track, message?: string) {
    super(
      message ??
        `[track:locked:${track}] Esta trilha ainda está bloqueada pelos pré-requisitos.`,
    );
    this.name = "TrackLockedError";
    this.track = track;
  }
}

export function isTrackLockedError(err: unknown): boolean {
  if (err instanceof TrackLockedError) {
    return true;
  }
  const text = err instanceof Error ? err.message : String(err);
  return text.includes("[track:locked:");
}

export function extractLockedTrackId(err: unknown): Track | null {
  if (err instanceof TrackLockedError) {
    return err.track;
  }
  const text = err instanceof Error ? err.message : String(err);
  const match = text.match(/\[track:locked:([a-z_]+)\]/);
  if (match && ALL_TRACKS.includes(match[1] as Track)) {
    return match[1] as Track;
  }
  return null;
}

/**
 * Minutos a leste de UTC (ex.: UTC-3 => -180).
 * O frontend envia `-new Date().getTimezoneOffset()`.
 */
export function getLocalTzOffsetMinutes(): number {
  const offset = -new Date().getTimezoneOffset();
  return offset === 0 ? 0 : offset;
}
