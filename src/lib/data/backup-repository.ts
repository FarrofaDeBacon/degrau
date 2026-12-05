import type {
  BackupCandidate,
  BackupResult,
  BackupStatus,
  RestoreStaged,
  StorageInfo,
  SupportInfo,
} from "./types";

export interface BackupRepository {
  exportBackup(): Promise<BackupResult | null>;
  pickBackupToRestore(
    panelToken?: string | null,
  ): Promise<BackupCandidate | null>;
  restoreBackup(
    token: string,
    panelToken?: string | null,
  ): Promise<RestoreStaged>;
  getBackupStatus(tzOffsetMinutes: number): Promise<BackupStatus>;
  getStorageInfo(): Promise<StorageInfo>;
  getSupportInfo(): Promise<SupportInfo>;
  ackRestoreNotice(): Promise<void>;
}
