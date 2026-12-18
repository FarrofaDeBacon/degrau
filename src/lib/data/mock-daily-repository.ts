import type { DailyRepository } from "./daily-repository";
import { mockGetDailyPlan, mockSetDailyBlockCount } from "./mock-backend";
import type { DailyPlan } from "./types";

export class MockDailyRepository implements DailyRepository {
  async getDailyPlan(
    studentId: string,
    tzOffsetMinutes: number,
  ): Promise<DailyPlan> {
    return mockGetDailyPlan(studentId, tzOffsetMinutes);
  }

  async setDailyBlockCount(count: number): Promise<number> {
    return mockSetDailyBlockCount(count);
  }
}
