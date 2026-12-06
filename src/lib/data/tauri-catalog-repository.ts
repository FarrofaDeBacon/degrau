import { invoke } from "@tauri-apps/api/core";
import type { CatalogRepository } from "./catalog-repository";
import type { TrackInfo, TrackStatusItem } from "./types";

export class TauriCatalogRepository implements CatalogRepository {
  async listTrackCatalog(): Promise<TrackInfo[]> {
    return invoke<TrackInfo[]>("list_track_catalog");
  }

  async getTrackStatus(studentId: string): Promise<TrackStatusItem[]> {
    return invoke<TrackStatusItem[]>("get_track_status", {
      payload: { student_id: studentId },
    });
  }

  async markStageIntroSeen(studentId: string, stageId: string): Promise<void> {
    await invoke("mark_stage_intro_seen", {
      payload: { student_id: studentId, stage_id: stageId },
    });
  }
}
