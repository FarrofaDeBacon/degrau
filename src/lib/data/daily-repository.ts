import type { DailyPlan } from "./types";

export interface DailyRepository {
  getDailyPlan(studentId: string, tzOffsetMinutes: number): Promise<DailyPlan>;
  setDailyBlockCount(count: 2 | 3): Promise<number>;
}
