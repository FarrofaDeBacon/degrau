import type {
  AnswerKey,
  GradeSubmission,
  GradedWorksheetResult,
  PlacementResult,
  PlacementResultDetail,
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
  ): Promise<PlacementResult>;
  getPlacementResult(worksheetId: string): Promise<PlacementResultDetail>;
}
