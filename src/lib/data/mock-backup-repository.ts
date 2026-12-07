import type { BackupRepository } from "./backup-repository";
import { requireMockParentSessionIfPinConfigured } from "./mock-panel-repository";
import {
  BackupValidationError,
  type BackupCandidate,
  type BackupResult,
  type BackupStatus,
  type BackupValidationReason,
  type BuildChannel,
  type RestoreNotice,
  type RestoreStaged,
  type StorageInfo,
  type SupportInfo,
} from "./types";

export interface MockBackupScenario {
  exportOutcome?: "ok" | "cancel" | "error";
  pickOutcome?: "ok" | "cancel" | BackupValidationReason;
  lastBackupAt?: string | null;
  daysSinceBackup?: number | null;
  reminderDue?: boolean;
  pendingNotice?: RestoreNotice | null;
  candidateStudentsCount?: number;
  candidateBlocksCount?: number;
  candidateWorksheetsCount?: number;
  candidateLastActivityAt?: string | null;
  candidateFileSizeBytes?: number;
  channel?: BuildChannel;
}

interface MockBackupInternalState {
  exportOutcome: "ok" | "cancel" | "error";
  pickOutcome: "ok" | "cancel" | BackupValidationReason;
  lastBackupAt: string | null;
  daysSinceBackup: number | null;
  reminderDue: boolean;
  pendingNotice: RestoreNotice | null;
  candidateStudentsCount: number;
  candidateBlocksCount: number;
  candidateWorksheetsCount: number;
  candidateLastActivityAt: string | null;
  candidateFileSizeBytes: number;
  channel: BuildChannel;
  validTokens: Set<string>;
  tokenSeq: number;
}

const DEFAULT_STATE = (): MockBackupInternalState => ({
  exportOutcome: "ok",
  pickOutcome: "ok",
  lastBackupAt: null,
  daysSinceBackup: null,
  reminderDue: false,
  pendingNotice: null,
  candidateStudentsCount: 2,
  candidateBlocksCount: 12,
  candidateWorksheetsCount: 3,
  candidateLastActivityAt: "2026-12-03T18:30:00Z",
  candidateFileSizeBytes: 53248,
  channel: "test",
  validTokens: new Set<string>(),
  tokenSeq: 1,
});

let state: MockBackupInternalState = DEFAULT_STATE();

declare global {
  interface Window {
    __DEGRAU_MOCK_BACKUP__?: {
      configure: (scenario: MockBackupScenario) => void;
      reset: () => void;
    };
  }
}

export function configureMockBackupState(scenario: MockBackupScenario): void {
  if (scenario.exportOutcome !== undefined) {
    state.exportOutcome = scenario.exportOutcome;
  }
  if (scenario.pickOutcome !== undefined) {
    state.pickOutcome = scenario.pickOutcome;
  }
  if (scenario.lastBackupAt !== undefined) {
    state.lastBackupAt = scenario.lastBackupAt;
  }
  if (scenario.daysSinceBackup !== undefined) {
    state.daysSinceBackup = scenario.daysSinceBackup;
  }
  if (scenario.reminderDue !== undefined) {
    state.reminderDue = scenario.reminderDue;
  }
  if (scenario.pendingNotice !== undefined) {
    state.pendingNotice = scenario.pendingNotice;
  }
  if (scenario.candidateStudentsCount !== undefined) {
    state.candidateStudentsCount = scenario.candidateStudentsCount;
  }
  if (scenario.candidateBlocksCount !== undefined) {
    state.candidateBlocksCount = scenario.candidateBlocksCount;
  }
  if (scenario.candidateWorksheetsCount !== undefined) {
    state.candidateWorksheetsCount = scenario.candidateWorksheetsCount;
  }
  if (scenario.candidateLastActivityAt !== undefined) {
    state.candidateLastActivityAt = scenario.candidateLastActivityAt;
  }
  if (scenario.candidateFileSizeBytes !== undefined) {
    state.candidateFileSizeBytes = scenario.candidateFileSizeBytes;
  }
  if (scenario.channel !== undefined) {
    state.channel = scenario.channel;
  }
}

export function resetMockBackupState(): void {
  state = DEFAULT_STATE();
}

function attachDevWindowBridge(): void {
  if (typeof window !== "undefined" && import.meta.env.DEV) {
    window.__DEGRAU_MOCK_BACKUP__ = {
      configure: configureMockBackupState,
      reset: resetMockBackupState,
    };
  }
}

export class MockBackupRepository implements BackupRepository {
  constructor() {
    attachDevWindowBridge();
  }

  async exportBackup(): Promise<BackupResult | null> {
    if (state.exportOutcome === "cancel") {
      return null;
    }
    if (state.exportOutcome === "error") {
      throw new Error("Não foi possível gravar o arquivo de backup.");
    }
    const createdAt = "2026-12-04T12:00:00Z";
    state.lastBackupAt = createdAt;
    state.daysSinceBackup = 0;
    state.reminderDue = false;
    return {
      file_name: "degrau-backup-20261204-090000.db",
      size_bytes: 53248,
      created_at: createdAt,
    };
  }

  async pickBackupToRestore(
    panelToken?: string | null,
  ): Promise<BackupCandidate | null> {
    requireMockParentSessionIfPinConfigured(panelToken);
    if (state.pickOutcome === "cancel") {
      return null;
    }
    if (state.pickOutcome !== "ok") {
      throw new BackupValidationError(state.pickOutcome);
    }
    const token = `mock-restore-token-${state.tokenSeq++}`;
    state.validTokens.add(token);
    return {
      token,
      info: {
        schema_version: 4,
        students_count: state.candidateStudentsCount,
        blocks_count: state.candidateBlocksCount,
        worksheets_count: state.candidateWorksheetsCount,
        last_activity_at: state.candidateLastActivityAt,
        file_size_bytes: state.candidateFileSizeBytes,
      },
    };
  }

  async restoreBackup(
    token: string,
    panelToken?: string | null,
  ): Promise<RestoreStaged> {
    requireMockParentSessionIfPinConfigured(panelToken);
    if (!state.validTokens.has(token)) {
      throw new Error(
        "Seleção de backup inválida ou expirada. Escolha o arquivo novamente.",
      );
    }
    state.validTokens.delete(token);
    return {
      staged: true,
      requires_reopen: true,
    };
  }

  async getBackupStatus(_tzOffsetMinutes: number): Promise<BackupStatus> {
    void _tzOffsetMinutes;
    return {
      last_backup_at: state.lastBackupAt,
      days_since_backup: state.daysSinceBackup,
      reminder_due: state.reminderDue,
      restore_outcome_pending_notice: state.pendingNotice,
    };
  }

  async getStorageInfo(): Promise<StorageInfo> {
    return {
      db_path:
        "C:\\Users\\Dev\\AppData\\Roaming\\com.degrau.desktop.dev\\degrau.db",
      log_dir: "C:\\Users\\Dev\\AppData\\Roaming\\com.degrau.desktop.dev\\logs",
      db_size_bytes: 65536,
      schema_version: 4,
      app_version: "0.13.0-dev",
      channel: state.channel,
    };
  }

  async getSupportInfo(): Promise<SupportInfo> {
    const lastBackup = state.lastBackupAt ?? "nenhum";
    const logDir = "C:\\Users\\Dev\\AppData\\Roaming\\com.degrau.desktop\\logs";
    const lines = [
      "Degrau — Informações para suporte",
      "Versão do app: 0.13.0-dev",
      "Versão do esquema: 4",
      "Sistema operacional: Windows (x86_64)",
      "WebView2: 131.0.2903.112",
      "Alunos ativos: 2",
      "Blocos concluídos: 12",
      "Folhas pendentes/corrigidas: 1/2",
      `Último backup: ${lastBackup}`,
      `Pasta de logs: ${logDir}`,
    ];
    return {
      app_version: "0.13.0-dev",
      schema_version: 4,
      os_info: "Windows (x86_64)",
      webview_version: "131.0.2903.112",
      active_students_count: 2,
      blocks_count: 12,
      pending_worksheets_count: 1,
      graded_worksheets_count: 2,
      last_backup_at: state.lastBackupAt,
      log_dir: logDir,
      formatted_text: lines.join("\n"),
    };
  }

  async ackRestoreNotice(): Promise<void> {
    state.pendingNotice = null;
  }
}
