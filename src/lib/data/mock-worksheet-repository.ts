import {
  mockChoosePdfExportFolder,
  mockCreatePlacementWorksheet,
  mockCreateWorksheets,
  mockExportWorksheetPdfs,
  mockGetAnswerKey,
  mockGetPdfExportFolder,
  mockGetPlacementResult,
  mockGetWorksheetForPrint,
  mockGradePlacementWorksheet,
  mockGradeWorksheet,
  mockListWorksheets,
  mockMarkWorksheetPrinted,
} from "./mock-backend";
import type {
  AnswerKey,
  GradeSubmission,
  GradedWorksheetResult,
  PdfExportKind,
  PdfExportResult,
  PlacementResult,
  PlacementResultDetail,
  PrintableWorksheet,
  Track,
  WorksheetStatus,
  WorksheetSummary,
} from "./types";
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
}
