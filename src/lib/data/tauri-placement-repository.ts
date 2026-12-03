import { invoke } from "@tauri-apps/api/core";
import type { PlacementRepository } from "./placement-repository";
import type { PlacementStep, Track } from "./types";

export class TauriPlacementRepository implements PlacementRepository {
  async startPlacement(
    studentId: string,
    track: Track,
  ): Promise<PlacementStep> {
    return invoke<PlacementStep>("start_placement", {
      payload: {
        student_id: studentId,
        track,
      },
    });
  }

  async placementAnswer(
    placementId: string,
    givenAnswer: string,
  ): Promise<PlacementStep> {
    return invoke<PlacementStep>("placement_answer", {
      payload: {
        placement_id: placementId,
        given_answer: givenAnswer,
      },
    });
  }

  async abortPlacement(placementId: string): Promise<void> {
    return invoke<void>("abort_placement", {
      payload: {
        placement_id: placementId,
      },
    });
  }
}
