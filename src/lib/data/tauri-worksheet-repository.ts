import { invoke } from "@tauri-apps/api/core";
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
import type { WorksheetRepository } from "./worksheet-repository";

export class TauriWorksheetRepository implements WorksheetRepository {
  async createWorksheets(
    studentId: string,
    track: Track,
    stageId: string | null,
    count: number,
  ): Promise<WorksheetSummary[]> {
    return invoke<WorksheetSummary[]>("create_worksheets", {
      payload: {
        student_id: studentId,
        track,
        stage_id: stageId,
        count,
      },
    });
  }

  async createPlacementWorksheet(
    studentId: string,
    track: Track,
  ): Promise<WorksheetSummary> {
    return invoke<WorksheetSummary>("create_placement_worksheet", {
      payload: {
        student_id: studentId,
        track,
      },
    });
  }

  async listWorksheets(
    studentId: string,
    status: WorksheetStatus | null = null,
  ): Promise<WorksheetSummary[]> {
    return invoke<WorksheetSummary[]>("list_worksheets", {
      payload: {
        student_id: studentId,
        status,
      },
    });
  }

  async getWorksheetForPrint(worksheetId: string): Promise<PrintableWorksheet> {
    return invoke<PrintableWorksheet>("get_worksheet_for_print", {
      payload: { worksheet_id: worksheetId },
    });
  }

  async getAnswerKey(worksheetId: string): Promise<AnswerKey> {
    return invoke<AnswerKey>("get_answer_key", {
      payload: { worksheet_id: worksheetId },
    });
  }

  async markWorksheetPrinted(worksheetId: string): Promise<WorksheetSummary> {
    return invoke<WorksheetSummary>("mark_worksheet_printed", {
      payload: { worksheet_id: worksheetId },
    });
  }

  async gradeWorksheet(
    studentId: string,
    worksheetId: string,
    submission: GradeSubmission,
    totalSeconds: number,
    tzOffsetMinutes: number,
  ): Promise<GradedWorksheetResult> {
    return invoke<GradedWorksheetResult>("grade_worksheet", {
      payload: {
        student_id: studentId,
        worksheet_id: worksheetId,
        submission,
        total_seconds: totalSeconds,
        tz_offset_minutes: tzOffsetMinutes,
      },
    });
  }

  async gradePlacementWorksheet(
    studentId: string,
    worksheetId: string,
    submission: GradeSubmission,
    totalSeconds: number | null = null,
  ): Promise<PlacementResult> {
    return invoke<PlacementResult>("grade_placement_worksheet", {
      payload: {
        student_id: studentId,
        worksheet_id: worksheetId,
        submission,
        ...(totalSeconds !== null ? { total_seconds: totalSeconds } : {}),
      },
    });
  }

  async getPlacementResult(
    worksheetId: string,
  ): Promise<PlacementResultDetail> {
    return invoke<PlacementResultDetail>("get_placement_result", {
      payload: { worksheet_id: worksheetId },
    });
  }

  async getPdfExportFolder(): Promise<string | null> {
    return invoke<string | null>("get_pdf_export_folder");
  }

  async choosePdfExportFolder(): Promise<string | null> {
    return invoke<string | null>("choose_pdf_export_folder");
  }

  async exportWorksheetPdfs(
    worksheetIds: string[],
    kind: PdfExportKind,
  ): Promise<PdfExportResult | null> {
    return invoke<PdfExportResult | null>("export_worksheet_pdfs", {
      payload: {
        worksheet_ids: worksheetIds,
        kind,
      },
    });
  }

  async getPaperPlan(
    studentId: string,
    tzOffsetMinutes: number,
  ): Promise<PaperPlan> {
    return invoke<PaperPlan>("get_paper_plan", {
      payload: {
        student_id: studentId,
        tz_offset_minutes: tzOffsetMinutes,
      },
    });
  }

  async prepareTodaySheets(
    studentId: string,
    track: Track,
    tzOffsetMinutes: number,
    count: number | null = null,
    forceNew = false,
  ): Promise<PrepareTodaySheetsResult> {
    return invoke<PrepareTodaySheetsResult>("prepare_today_sheets", {
      payload: {
        student_id: studentId,
        track,
        tz_offset_minutes: tzOffsetMinutes,
        ...(count !== null ? { count } : {}),
        force_new: forceNew,
      },
    });
  }

  async setTrackSheetsPerDay(
    token: string,
    studentId: string,
    track: Track,
    sheets: number | null,
  ): Promise<number | null> {
    return invoke<number | null>("set_track_sheets_per_day", {
      payload: {
        token,
        student_id: studentId,
        track,
        sheets,
      },
    });
  }
}
