import { invoke } from "@tauri-apps/api/core";
import type { DailyRepository } from "./daily-repository";
import type { DailyPlan } from "./types";

export class TauriDailyRepository implements DailyRepository {
  async getDailyPlan(
    studentId: string,
    tzOffsetMinutes: number,
  ): Promise<DailyPlan> {
    return invoke<DailyPlan>("get_daily_plan", {
      payload: {
        student_id: studentId,
        tz_offset_minutes: tzOffsetMinutes,
      },
    });
  }

  async setDailyBlockCount(count: number): Promise<number> {
    return invoke<number>("set_daily_block_count", {
      payload: { count },
    });
  }
}
