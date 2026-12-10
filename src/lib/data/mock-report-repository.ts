import { mockLatestPlacementByTrack, mockListStudents } from "./mock-backend";
import { validateMockPanelToken } from "./mock-panel-repository";
import type { ReportRepository } from "./report-repository";
import type {
  BlockDetailAttempt,
  BlockHistoryItem,
  BlockHistoryPage,
  CommonErrorsReport,
  DailyActivityDay,
  PanelStudent,
  ReportRangeDays,
  StreakSummary,
  StudentOverviewReport,
} from "./types";

const ANA_ID = "01950000-0000-7000-8000-000000000101";
const PEDRO_ID = "01950000-0000-7000-8000-000000000102";

const MOCK_PANEL_STUDENTS: PanelStudent[] = [
  {
    id: ANA_ID,
    name: "Ana",
    birth_year: 2017,
    archived: false,
  },
  {
    id: PEDRO_ID,
    name: "Pedro",
    birth_year: 2015,
    archived: true,
  },
];

function formatLocalDay(date: Date): number {
  return (
    date.getFullYear() * 10000 + (date.getMonth() + 1) * 100 + date.getDate()
  );
}

function buildDailySeries(
  rangeDays: ReportRangeDays,
  studentId: string,
): DailyActivityDay[] {
  const today = new Date();
  const days: DailyActivityDay[] = [];
  for (let offset = rangeDays - 1; offset >= 0; offset -= 1) {
    const d = new Date(
      today.getFullYear(),
      today.getMonth(),
      today.getDate() - offset,
    );
    const localDay = formatLocalDay(d);
    if (studentId === ANA_ID) {
      if (offset === 0) {
        days.push({
          local_day: localDay,
          blocks_count: 2,
          questions_count: 40,
          correct_count: 37,
          total_seconds: 340,
          screen_blocks: 1,
          paper_blocks: 1,
        });
      } else if (offset === 1) {
        days.push({
          local_day: localDay,
          blocks_count: 1,
          questions_count: 20,
          correct_count: 19,
          total_seconds: 170,
          screen_blocks: 1,
          paper_blocks: 0,
        });
      } else if (offset === 2) {
        days.push({
          local_day: localDay,
          blocks_count: 1,
          questions_count: 20,
          correct_count: 18,
          total_seconds: 210,
          screen_blocks: 0,
          paper_blocks: 1,
        });
      } else if (offset === 12) {
        days.push({
          local_day: localDay,
          blocks_count: 2,
          questions_count: 40,
          correct_count: 36,
          total_seconds: 380,
          screen_blocks: 2,
          paper_blocks: 0,
        });
      } else {
        days.push({
          local_day: localDay,
          blocks_count: 0,
          questions_count: 0,
          correct_count: 0,
          total_seconds: 0,
          screen_blocks: 0,
          paper_blocks: 0,
        });
      }
    } else {
      if (offset === 3) {
        days.push({
          local_day: localDay,
          blocks_count: 1,
          questions_count: 20,
          correct_count: 17,
          total_seconds: 240,
          screen_blocks: 1,
          paper_blocks: 0,
        });
      } else {
        days.push({
          local_day: localDay,
          blocks_count: 0,
          questions_count: 0,
          correct_count: 0,
          total_seconds: 0,
          screen_blocks: 0,
          paper_blocks: 0,
        });
      }
    }
  }
  return days;
}

function buildAnaHistory(): BlockHistoryItem[] {
  const today = new Date();
  const d0 = formatLocalDay(today);
  const d1 = formatLocalDay(
    new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1),
  );
  const d2 = formatLocalDay(
    new Date(today.getFullYear(), today.getMonth(), today.getDate() - 2),
  );
  return [
    {
      block_result_id: "01950000-0000-7000-8000-000000000301",
      local_day: d0,
      track: "addition",
      stage_id: "addition.04",
      origin: "screen",
      accuracy_percent: 95,
      avg_millis_per_question: 8100,
      outcome: "advance",
      short_code: null,
    },
    {
      block_result_id: "01950000-0000-7000-8000-000000000302",
      local_day: d0,
      track: "multiplication",
      stage_id: "multiplication.04",
      origin: "paper",
      accuracy_percent: 90,
      avg_millis_per_question: 9000,
      outcome: "repeat",
      short_code: "F-0001",
    },
    {
      block_result_id: "01950000-0000-7000-8000-000000000303",
      local_day: d1,
      track: "subtraction",
      stage_id: "subtraction.04",
      origin: "screen",
      accuracy_percent: 95,
      avg_millis_per_question: 8500,
      outcome: "advance",
      short_code: null,
    },
    {
      block_result_id: "01950000-0000-7000-8000-000000000304",
      local_day: d2,
      track: "addition",
      stage_id: "addition.03",
      origin: "paper",
      accuracy_percent: 90,
      avg_millis_per_question: 10500,
      outcome: "repeat",
      short_code: "F-0002",
    },
  ];
}

function buildPedroHistory(): BlockHistoryItem[] {
  const today = new Date();
  const d3 = formatLocalDay(
    new Date(today.getFullYear(), today.getMonth(), today.getDate() - 3),
  );
  return [
    {
      block_result_id: "01950000-0000-7000-8000-000000000401",
      local_day: d3,
      track: "division",
      stage_id: "division.03",
      origin: "screen",
      accuracy_percent: 85,
      avg_millis_per_question: 12000,
      outcome: "repeat",
      short_code: null,
    },
  ];
}

export class MockReportRepository implements ReportRepository {
  async listPanelStudents(token: string): Promise<PanelStudent[]> {
    validateMockPanelToken(token);
    const created = mockListStudents().map((s) => ({
      id: s.id,
      name: s.name,
      birth_year: s.birth_year,
      archived: !s.active || s.deleted_at !== null,
    }));
    const existingIds = new Set(MOCK_PANEL_STUDENTS.map((s) => s.id));
    const extras = created.filter((s) => !existingIds.has(s.id));
    return [...MOCK_PANEL_STUDENTS.map((s) => ({ ...s })), ...extras];
  }

  async getStudentOverview(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    _tzOffsetMinutes: number,
  ): Promise<StudentOverviewReport> {
    validateMockPanelToken(token);
    void _tzOffsetMinutes;
    const today = formatLocalDay(new Date());
    const latestPlacements = mockLatestPlacementByTrack(studentId);
    const withPlacements = (
      report: StudentOverviewReport,
    ): StudentOverviewReport => ({
      ...report,
      tracks: report.tracks.map((tr) => ({
        ...tr,
        latest_placement: latestPlacements.get(tr.track) ?? null,
      })),
    });
    if (studentId === ANA_ID) {
      const bonus = rangeDays === 7 ? 0 : 2;
      return withPlacements({
        student_id: ANA_ID,
        range_days: rangeDays,
        tracks: [
          {
            track: "addition",
            current_stage: "addition.04",
            stage_index: 4,
            total_stages: 9,
            track_completed: false,
            blocks_in_range: 2 + bonus,
            accuracy_percent: rangeDays === 7 ? 92 : 91,
            advance_count: 1 + (bonus > 0 ? 1 : 0),
            repeat_count: 1 + (bonus > 0 ? 1 : 0),
            regress_count: 0,
            last_activity_day: today,
          },
          {
            track: "subtraction",
            current_stage: "subtraction.04",
            stage_index: 4,
            total_stages: 9,
            track_completed: false,
            blocks_in_range: 1,
            accuracy_percent: 95,
            advance_count: 1,
            repeat_count: 0,
            regress_count: 0,
            last_activity_day: today,
          },
          {
            track: "multiplication",
            current_stage: "multiplication.04",
            stage_index: 4,
            total_stages: 7,
            track_completed: false,
            blocks_in_range: 1,
            accuracy_percent: 90,
            advance_count: 0,
            repeat_count: 1,
            regress_count: 0,
            last_activity_day: today,
          },
          {
            track: "division",
            current_stage: "division.01",
            stage_index: 1,
            total_stages: 5,
            track_completed: false,
            blocks_in_range: 0,
            accuracy_percent: null,
            advance_count: 0,
            repeat_count: 0,
            regress_count: 0,
            last_activity_day: null,
          },
          {
            track: "factors",
            current_stage: "factors.01",
            stage_index: 1,
            total_stages: 8,
            track_completed: false,
            blocks_in_range: 0,
            accuracy_percent: null,
            advance_count: 0,
            repeat_count: 0,
            regress_count: 0,
            last_activity_day: null,
          },
          {
            track: "fractions",
            current_stage: "fractions.01",
            stage_index: 1,
            total_stages: 16,
            track_completed: false,
            blocks_in_range: 0,
            accuracy_percent: null,
            advance_count: 0,
            repeat_count: 0,
            regress_count: 0,
            last_activity_day: null,
          },
          {
            track: "decimals",
            current_stage: "decimals.01",
            stage_index: 1,
            total_stages: 16,
            track_completed: false,
            blocks_in_range: 0,
            accuracy_percent: null,
            advance_count: 0,
            repeat_count: 0,
            regress_count: 0,
            last_activity_day: null,
          },
          {
            track: "percent",
            current_stage: "percent.01",
            stage_index: 1,
            total_stages: 15,
            track_completed: false,
            blocks_in_range: 0,
            accuracy_percent: null,
            advance_count: 0,
            repeat_count: 0,
            regress_count: 0,
            last_activity_day: null,
          },
          {
            track: "powers",
            current_stage: "powers.01",
            stage_index: 1,
            total_stages: 12,
            track_completed: false,
            blocks_in_range: 0,
            accuracy_percent: null,
            advance_count: 0,
            repeat_count: 0,
            regress_count: 0,
            last_activity_day: null,
          },
        ],
      });
    }

    return withPlacements({
      student_id: studentId,
      range_days: rangeDays,
      tracks: [
        {
          track: "addition",
          current_stage: "addition.09",
          stage_index: 9,
          total_stages: 9,
          track_completed: true,
          blocks_in_range: 0,
          accuracy_percent: null,
          advance_count: 0,
          repeat_count: 0,
          regress_count: 0,
          last_activity_day: null,
        },
        {
          track: "subtraction",
          current_stage: "subtraction.05",
          stage_index: 5,
          total_stages: 9,
          track_completed: false,
          blocks_in_range: 0,
          accuracy_percent: null,
          advance_count: 0,
          repeat_count: 0,
          regress_count: 0,
          last_activity_day: null,
        },
        {
          track: "multiplication",
          current_stage: "multiplication.05",
          stage_index: 5,
          total_stages: 7,
          track_completed: false,
          blocks_in_range: 0,
          accuracy_percent: null,
          advance_count: 0,
          repeat_count: 0,
          regress_count: 0,
          last_activity_day: null,
        },
        {
          track: "division",
          current_stage: "division.03",
          stage_index: 3,
          total_stages: 5,
          track_completed: false,
          blocks_in_range: 1,
          accuracy_percent: 85,
          advance_count: 0,
          repeat_count: 1,
          regress_count: 0,
          last_activity_day: today,
        },
        {
          track: "factors",
          current_stage: "factors.01",
          stage_index: 1,
          total_stages: 8,
          track_completed: false,
          blocks_in_range: 0,
          accuracy_percent: null,
          advance_count: 0,
          repeat_count: 0,
          regress_count: 0,
          last_activity_day: null,
        },
        {
          track: "fractions",
          current_stage: "fractions.01",
          stage_index: 1,
          total_stages: 16,
          track_completed: false,
          blocks_in_range: 0,
          accuracy_percent: null,
          advance_count: 0,
          repeat_count: 0,
          regress_count: 0,
          last_activity_day: null,
        },
        {
          track: "decimals",
          current_stage: "decimals.01",
          stage_index: 1,
          total_stages: 16,
          track_completed: false,
          blocks_in_range: 0,
          accuracy_percent: null,
          advance_count: 0,
          repeat_count: 0,
          regress_count: 0,
          last_activity_day: null,
        },
        {
          track: "percent",
          current_stage: "percent.01",
          stage_index: 1,
          total_stages: 15,
          track_completed: false,
          blocks_in_range: 0,
          accuracy_percent: null,
          advance_count: 0,
          repeat_count: 0,
          regress_count: 0,
          last_activity_day: null,
        },
        {
          track: "powers",
          current_stage: "powers.01",
          stage_index: 1,
          total_stages: 12,
          track_completed: false,
          blocks_in_range: 0,
          accuracy_percent: null,
          advance_count: 0,
          repeat_count: 0,
          regress_count: 0,
          last_activity_day: null,
        },
      ],
    });
  }

  async getDailyActivity(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    _tzOffsetMinutes: number,
  ): Promise<DailyActivityDay[]> {
    validateMockPanelToken(token);
    void _tzOffsetMinutes;
    return buildDailySeries(rangeDays, studentId);
  }

  async getStreaks(
    token: string,
    studentId: string,
    _tzOffsetMinutes: number,
  ): Promise<StreakSummary> {
    validateMockPanelToken(token);
    void _tzOffsetMinutes;
    if (studentId === ANA_ID) {
      return {
        current_streak_days: 3,
        longest_streak_days: 6,
      };
    }
    return {
      current_streak_days: 0,
      longest_streak_days: 4,
    };
  }

  async getCommonErrors(
    token: string,
    studentId: string,
    rangeDays: ReportRangeDays,
    _tzOffsetMinutes: number,
  ): Promise<CommonErrorsReport> {
    validateMockPanelToken(token);
    void _tzOffsetMinutes;
    if (studentId === ANA_ID) {
      const extra = rangeDays === 7 ? 0 : 3;
      return {
        total_errors: 10 + extra,
        top_tags: [
          {
            tag: "times_table_7",
            count: 5 + extra,
            percent_of_errors: Math.floor(((5 + extra) * 100) / (10 + extra)),
          },
          {
            tag: "carry",
            count: 3,
            percent_of_errors: Math.floor((3 * 100) / (10 + extra)),
          },
          {
            tag: "borrow",
            count: 2,
            percent_of_errors: Math.floor((2 * 100) / (10 + extra)),
          },
        ],
        top_missed_prompts: [
          {
            prompt: "7 × 8",
            wrong_count: 4,
            total_count: 6,
          },
          {
            prompt: "28 + 17",
            wrong_count: 2,
            total_count: 4,
          },
        ],
      };
    }

    return {
      total_errors: 3,
      top_tags: [
        {
          tag: "remainder",
          count: 3,
          percent_of_errors: 100,
        },
      ],
      top_missed_prompts: [
        {
          prompt: "29 ÷ 4",
          wrong_count: 2,
          total_count: 3,
        },
      ],
    };
  }

  async getBlockHistory(
    token: string,
    studentId: string,
    limit: number,
    offset: number,
    _tzOffsetMinutes: number,
  ): Promise<BlockHistoryPage> {
    validateMockPanelToken(token);
    void _tzOffsetMinutes;
    const all = studentId === ANA_ID ? buildAnaHistory() : buildPedroHistory();
    const safeLimit = Math.min(Math.max(limit, 1), 50);
    return {
      total: all.length,
      items: all.slice(offset, offset + safeLimit),
    };
  }

  async getBlockDetail(
    token: string,
    blockResultId: string,
  ): Promise<BlockDetailAttempt[]> {
    validateMockPanelToken(token);
    if (blockResultId === "01950000-0000-7000-8000-000000000302") {
      return [
        {
          position: 1,
          prompt: "7 × 6",
          expected_display: "42",
          given_answer: "42",
          is_correct: true,
          elapsed_ms: null,
        },
        {
          position: 2,
          prompt: "7 × 8",
          expected_display: "56",
          given_answer: null,
          is_correct: false,
          elapsed_ms: null,
        },
        {
          position: 3,
          prompt: "7 × 9",
          expected_display: "63",
          given_answer: "63",
          is_correct: true,
          elapsed_ms: null,
        },
      ];
    }

    return [
      {
        position: 1,
        prompt: "18 + 7",
        expected_display: "25",
        given_answer: "25",
        is_correct: true,
        elapsed_ms: 5200,
      },
      {
        position: 2,
        prompt: "28 + 17",
        expected_display: "45",
        given_answer: "44",
        is_correct: false,
        elapsed_ms: 9400,
      },
      {
        position: 3,
        prompt: "19 + 14",
        expected_display: "33",
        given_answer: "33",
        is_correct: true,
        elapsed_ms: 6800,
      },
    ];
  }
}
