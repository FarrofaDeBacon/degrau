import type { TrackInfo, TrackStatusItem } from "./types";

export interface CatalogRepository {
  listTrackCatalog(): Promise<TrackInfo[]>;
  getTrackStatus(studentId: string): Promise<TrackStatusItem[]>;
  markStageIntroSeen(studentId: string, stageId: string): Promise<void>;
}
