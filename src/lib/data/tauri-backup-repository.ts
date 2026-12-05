import { invoke } from "@tauri-apps/api/core";
import type { BackupRepository } from "./backup-repository";
import {
  BackupValidationError,
  extractBackupValidationReason,
  type BackupCandidate,
  type BackupResult,
  type BackupStatus,
  type RestoreStaged,
  type StorageInfo,
} from "./types";

function wrapBackupError(err: unknown): never {
  const reason = extractBackupValidationReason(err);
  if (reason) {
    throw new BackupValidationError(
      reason,
      err instanceof Error ? err.message : String(err),
    );
  }
  throw err instanceof Error ? err : new Error(String(err));
}

export class TauriBackupRepository implements BackupRepository {
  async exportBackup(): Promise<BackupResult | null> {
    try {
      return await invoke<BackupResult | null>("export_backup");
    } catch (err) {
      wrapBackupError(err);
    }
  }

  async pickBackupToRestore(): Promise<BackupCandidate | null> {
    try {
      return await invoke<BackupCandidate | null>("pick_backup_to_restore");
    } catch (err) {
      wrapBackupError(err);
    }
  }

  async restoreBackup(token: string): Promise<RestoreStaged> {
    try {
      return await invoke<RestoreStaged>("restore_backup", {
        payload: { token },
      });
    } catch (err) {
      wrapBackupError(err);
    }
  }

  async getBackupStatus(tzOffsetMinutes: number): Promise<BackupStatus> {
    return invoke<BackupStatus>("get_backup_status", {
      payload: { tz_offset_minutes: tzOffsetMinutes },
    });
  }

  async getStorageInfo(): Promise<StorageInfo> {
    return invoke<StorageInfo>("get_storage_info");
  }

  async ackRestoreNotice(): Promise<void> {
    await invoke<void>("ack_restore_notice");
  }
}
