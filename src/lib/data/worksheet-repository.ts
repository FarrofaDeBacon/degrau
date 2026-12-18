import type {
  AnswerKey,
  GradeSubmission,
  GradedWorksheetResult,
  PaperPlan,
  PdfExportKind,
  PdfExportResult,
  PlacementResult,
  PlacementResultDetail,
  PrepareTodaySheetsResult,
  PrintableWorksheet,
  Track,
  WorksheetStatus,
  WorksheetSummary,
} from "./types";

export interface WorksheetRepository {
  createWorksheets(
    studentId: string,
    track: Track,
    stageId: string | null,
    count: number,
  ): Promise<WorksheetSummary[]>;
  createPlacementWorksheet(
    studentId: string,
    track: Track,
  ): Promise<WorksheetSummary>;
  listWorksheets(
    studentId: string,
    status?: WorksheetStatus | null,
  ): Promise<WorksheetSummary[]>;
  getWorksheetForPrint(worksheetId: string): Promise<PrintableWorksheet>;
  getAnswerKey(worksheetId: string): Promise<AnswerKey>;
  markWorksheetPrinted(worksheetId: string): Promise<WorksheetSummary>;
  gradeWorksheet(
    studentId: string,
    worksheetId: string,
    submission: GradeSubmission,
    totalSeconds: number,
    tzOffsetMinutes: number,
  ): Promise<GradedWorksheetResult>;
  gradePlacementWorksheet(
    studentId: string,
    worksheetId: string,
    submission: GradeSubmission,
    totalSeconds?: number | null,
  ): Promise<PlacementResult>;
  getPlacementResult(worksheetId: string): Promise<PlacementResultDetail>;
  getPdfExportFolder(): Promise<string | null>;
  choosePdfExportFolder(): Promise<string | null>;
  exportWorksheetPdfs(
    worksheetIds: string[],
    kind: PdfExportKind,
  ): Promise<PdfExportResult | null>;
  getPaperPlan(studentId: string, tzOffsetMinutes: number): Promise<PaperPlan>;
  prepareTodaySheets(
    studentId: string,
    track: Track,
    tzOffsetMinutes: number,
    count?: number | null,
    forceNew?: boolean,
  ): Promise<PrepareTodaySheetsResult>;
  setTrackSheetsPerDay(
    token: string,
    studentId: string,
    track: Track,
    sheets: number | null,
  ): Promise<number | null>;
}
