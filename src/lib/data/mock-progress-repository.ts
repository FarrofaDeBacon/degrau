import { mockGetProgress } from "./mock-backend";
import type { ProgressRepository } from "./progress-repository";
import type { StudentProgressOverview } from "./types";

export class MockProgressRepository implements ProgressRepository {
  async getProgress(studentId: string): Promise<StudentProgressOverview> {
    return mockGetProgress(studentId);
  }
}
