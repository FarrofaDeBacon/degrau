import type { CatalogRepository } from "./catalog-repository";
import {
  mockGetTrackStatus,
  mockListTrackCatalog,
  mockMarkStageIntroSeen,
} from "./mock-backend";
import type { TrackInfo, TrackStatusItem } from "./types";

export class MockCatalogRepository implements CatalogRepository {
  async listTrackCatalog(): Promise<TrackInfo[]> {
    return mockListTrackCatalog();
  }

  async getTrackStatus(studentId: string): Promise<TrackStatusItem[]> {
    return mockGetTrackStatus(studentId);
  }

  async markStageIntroSeen(studentId: string, stageId: string): Promise<void> {
    mockMarkStageIntroSeen(studentId, stageId);
  }
}
