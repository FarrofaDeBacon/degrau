import { invoke } from "@tauri-apps/api/core";
import type { ProgressRepository } from "./progress-repository";
import type { StudentProgressOverview } from "./types";

export class TauriProgressRepository implements ProgressRepository {
  async getProgress(studentId: string): Promise<StudentProgressOverview> {
    return invoke<StudentProgressOverview>("get_progress", {
      payload: { student_id: studentId },
    });
  }
}
