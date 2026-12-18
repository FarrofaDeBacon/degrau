import {
  mockChoosePdfExportFolder,
  mockCreatePlacementWorksheet,
  mockCreateWorksheets,
  mockExportWorksheetPdfs,
  mockGetAnswerKey,
  mockGetPaperPlan,
  mockGetPdfExportFolder,
  mockGetPlacementResult,
  mockGetWorksheetForPrint,
  mockGradePlacementWorksheet,
  mockGradeWorksheet,
  mockListWorksheets,
  mockMarkWorksheetPrinted,
  mockPrepareTodaySheets,
  mockSetTrackSheetsPerDay,
} from "./mock-backend";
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
import { validateMockPanelToken } from "./mock-panel-repository";
import type { WorksheetRepository } from "./worksheet-repository";

export class MockWorksheetRepository implements WorksheetRepository {
  async createWorksheets(
    studentId: string,
    track: Track,
    stageId: string | null,
    count: number,
  ): Promise<WorksheetSummary[]> {
    return mockCreateWorksheets(studentId, track, stageId, count);
  }

  async createPlacementWorksheet(
    studentId: string,
    track: Track,
  ): Promise<WorksheetSummary> {
    return mockCreatePlacementWorksheet(studentId, track);
  }

  async listWorksheets(
    studentId: string,
    status: WorksheetStatus | null = null,
  ): Promise<WorksheetSummary[]> {
    return mockListWorksheets(studentId, status);
  }

  async getWorksheetForPrint(worksheetId: string): Promise<PrintableWorksheet> {
    return mockGetWorksheetForPrint(worksheetId);
  }

  async getAnswerKey(worksheetId: string): Promise<AnswerKey> {
    return mockGetAnswerKey(worksheetId);
  }

  async markWorksheetPrinted(worksheetId: string): Promise<WorksheetSummary> {
    return mockMarkWorksheetPrinted(worksheetId);
  }

  async gradeWorksheet(
    studentId: string,
    worksheetId: string,
    submission: GradeSubmission,
    totalSeconds: number,
    tzOffsetMinutes: number,
  ): Promise<GradedWorksheetResult> {
    return mockGradeWorksheet(
      studentId,
      worksheetId,
      submission,
      totalSeconds,
      tzOffsetMinutes,
    );
  }

  async gradePlacementWorksheet(
    studentId: string,
    worksheetId: string,
    submission: GradeSubmission,
    totalSeconds: number | null = null,
  ): Promise<PlacementResult> {
    return mockGradePlacementWorksheet(
      studentId,
      worksheetId,
      submission,
      totalSeconds,
    );
  }

  async getPlacementResult(
    worksheetId: string,
  ): Promise<PlacementResultDetail> {
    return mockGetPlacementResult(worksheetId);
  }

  async getPdfExportFolder(): Promise<string | null> {
    return mockGetPdfExportFolder();
  }

  async choosePdfExportFolder(): Promise<string | null> {
    return mockChoosePdfExportFolder();
  }

  async exportWorksheetPdfs(
    worksheetIds: string[],
    kind: PdfExportKind,
  ): Promise<PdfExportResult | null> {
    return mockExportWorksheetPdfs(worksheetIds, kind);
  }

  async getPaperPlan(
    studentId: string,
    tzOffsetMinutes: number,
  ): Promise<PaperPlan> {
    return mockGetPaperPlan(studentId, tzOffsetMinutes);
  }

  async prepareTodaySheets(
    studentId: string,
    track: Track,
    tzOffsetMinutes: number,
    count: number | null = null,
    forceNew = false,
  ): Promise<PrepareTodaySheetsResult> {
    return mockPrepareTodaySheets(
      studentId,
      track,
      tzOffsetMinutes,
      count,
      forceNew,
    );
  }

  async setTrackSheetsPerDay(
    token: string,
    studentId: string,
    track: Track,
    sheets: number | null,
  ): Promise<number | null> {
    validateMockPanelToken(token);
    return mockSetTrackSheetsPerDay(studentId, track, sheets);
  }
}
