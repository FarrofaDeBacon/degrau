import type { StudentProgressOverview } from "./types";

export interface ProgressRepository {
  getProgress(studentId: string): Promise<StudentProgressOverview>;
}
