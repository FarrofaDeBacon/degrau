import type {
  BlockDetailAttempt,
  BlockHistoryPage,
  CommonErrorsReport,
  DailyActivityDay,
  PanelStudent,
  ReportRangeDays,
  StreakSummary,
  StudentOverviewReport,
} from "./types";

export interface ReportRepository {
  listPanelStudents(token: string): Promise<PanelStudent[]>;
  getStudentOverview(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    tzOffsetMinutes: number,
  ): Promise<StudentOverviewReport>;
  getDailyActivity(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    tzOffsetMinutes: number,
  ): Promise<DailyActivityDay[]>;
  getStreaks(
    token: string,
    studentId: string,
    tzOffsetMinutes: number,
  ): Promise<StreakSummary>;
  getCommonErrors(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    tzOffsetMinutes: number,
  ): Promise<CommonErrorsReport>;
  getBlockHistory(
    token: string,
    studentId: string,
    limit: number,
    offset: number,
    tzOffsetMinutes: number,
  ): Promise<BlockHistoryPage>;
  getBlockDetail(
    token: string,
    blockResultId: string,
  ): Promise<BlockDetailAttempt[]>;
}
