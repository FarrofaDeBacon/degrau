import type {
  BackupCandidate,
  BackupResult,
  BackupStatus,
  RestoreStaged,
  StorageInfo,
} from "./types";

export interface BackupRepository {
  exportBackup(): Promise<BackupResult | null>;
  pickBackupToRestore(): Promise<BackupCandidate | null>;
  restoreBackup(token: string): Promise<RestoreStaged>;
  getBackupStatus(tzOffsetMinutes: number): Promise<BackupStatus>;
  getStorageInfo(): Promise<StorageInfo>;
  ackRestoreNotice(): Promise<void>;
}
