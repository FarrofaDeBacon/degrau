import {
  mockAbortPlacement,
  mockPlacementAnswer,
  mockStartPlacement,
} from "./mock-backend";
import type { PlacementRepository } from "./placement-repository";
import type { PlacementStep, Track } from "./types";

export class MockPlacementRepository implements PlacementRepository {
  async startPlacement(
    studentId: string,
    track: Track,
  ): Promise<PlacementStep> {
    return mockStartPlacement(studentId, track);
  }

  async placementAnswer(
    placementId: string,
    givenAnswer: string,
  ): Promise<PlacementStep> {
    return mockPlacementAnswer(placementId, givenAnswer);
  }

  async abortPlacement(placementId: string): Promise<void> {
    mockAbortPlacement(placementId);
  }
}
