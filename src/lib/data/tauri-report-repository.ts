import { invoke } from "@tauri-apps/api/core";
import type { ReportRepository } from "./report-repository";
import {
  isPanelSessionExpiredError,
  PanelSessionExpiredError,
  type BlockDetailAttempt,
  type BlockHistoryPage,
  type CommonErrorsReport,
  type DailyActivityDay,
  type PanelStudent,
  type ReportRangeDays,
  type StreakSummary,
  type StudentOverviewReport,
} from "./types";

function mapReportError(err: unknown): Error {
  if (isPanelSessionExpiredError(err)) {
    return new PanelSessionExpiredError(
      err instanceof Error ? err.message : String(err),
    );
  }
  return err instanceof Error ? err : new Error(String(err));
}

export class TauriReportRepository implements ReportRepository {
  async listPanelStudents(token: string): Promise<PanelStudent[]> {
    try {
      return await invoke<PanelStudent[]>("list_panel_students", {
        payload: { token },
      });
    } catch (err) {
      throw mapReportError(err);
    }
  }

  async getStudentOverview(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    tzOffsetMinutes: number,
  ): Promise<StudentOverviewReport> {
    try {
      return await invoke<StudentOverviewReport>("get_student_overview", {
        payload: {
          token,
          student_id: studentId,
          range_days: rangeDays,
          tz_offset_minutes: tzOffsetMinutes,
        },
      });
    } catch (err) {
      throw mapReportError(err);
    }
  }

  async getDailyActivity(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    tzOffsetMinutes: number,
  ): Promise<DailyActivityDay[]> {
    try {
      return await invoke<DailyActivityDay[]>("get_daily_activity", {
        payload: {
          token,
          student_id: studentId,
          range_days: rangeDays,
          tz_offset_minutes: tzOffsetMinutes,
        },
      });
    } catch (err) {
      throw mapReportError(err);
    }
  }

  async getStreaks(
    token: string,
    studentId: string,
    tzOffsetMinutes: number,
  ): Promise<StreakSummary> {
    try {
      return await invoke<StreakSummary>("get_streaks", {
        payload: {
          token,
          student_id: studentId,
          tz_offset_minutes: tzOffsetMinutes,
        },
      });
    } catch (err) {
      throw mapReportError(err);
    }
  }

  async getCommonErrors(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    tzOffsetMinutes: number,
  ): Promise<CommonErrorsReport> {
    try {
      return await invoke<CommonErrorsReport>("get_common_errors", {
        payload: {
          token,
          student_id: studentId,
          range_days: rangeDays,
          tz_offset_minutes: tzOffsetMinutes,
        },
      });
    } catch (err) {
      throw mapReportError(err);
    }
  }

  async getBlockHistory(
    token: string,
    studentId: string,
    limit: number,
    offset: number,
    tzOffsetMinutes: number,
  ): Promise<BlockHistoryPage> {
    try {
      return await invoke<BlockHistoryPage>("get_block_history", {
        payload: {
          token,
          student_id: studentId,
          limit,
          offset,
          tz_offset_minutes: tzOffsetMinutes,
        },
      });
    } catch (err) {
      throw mapReportError(err);
    }
  }

  async getBlockDetail(
    token: string,
    blockResultId: string,
  ): Promise<BlockDetailAttempt[]> {
    try {
      return await invoke<BlockDetailAttempt[]>("get_block_detail", {
        payload: {
          token,
          block_result_id: blockResultId,
        },
      });
    } catch (err) {
      throw mapReportError(err);
    }
  }
}
