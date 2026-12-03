import type { PlacementStep, Track } from "./types";

export interface PlacementRepository {
  startPlacement(studentId: string, track: Track): Promise<PlacementStep>;
  placementAnswer(
    placementId: string,
    givenAnswer: string,
  ): Promise<PlacementStep>;
  abortPlacement(placementId: string): Promise<void>;
}
