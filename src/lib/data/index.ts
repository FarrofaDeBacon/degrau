import type { BackupRepository } from "./backup-repository";
import type { BlockRepository } from "./block-repository";
import type { CatalogRepository } from "./catalog-repository";
import type { DailyRepository } from "./daily-repository";
import { MockBackupRepository } from "./mock-backup-repository";
import { MockBlockRepository } from "./mock-block-repository";
import { MockCatalogRepository } from "./mock-catalog-repository";
import { MockDailyRepository } from "./mock-daily-repository";
import { MockPanelRepository } from "./mock-panel-repository";
import { MockPlacementRepository } from "./mock-placement-repository";
import { MockProgressRepository } from "./mock-progress-repository";
import { MockReportRepository } from "./mock-report-repository";
import { MockStudentRepository } from "./mock-student-repository";
import { MockSystemRepository } from "./mock-system-repository";
import { MockWorksheetRepository } from "./mock-worksheet-repository";
import type { PanelRepository } from "./panel-repository";
import type { PlacementRepository } from "./placement-repository";
import type { ProgressRepository } from "./progress-repository";
import type { ReportRepository } from "./report-repository";
import type { StudentRepository } from "./student-repository";
import type { SystemRepository } from "./system-repository";
import type { WorksheetRepository } from "./worksheet-repository";
import { TauriBackupRepository } from "./tauri-backup-repository";
import { TauriBlockRepository } from "./tauri-block-repository";
import { TauriCatalogRepository } from "./tauri-catalog-repository";
import { TauriDailyRepository } from "./tauri-daily-repository";
import { TauriPanelRepository } from "./tauri-panel-repository";
import { TauriPlacementRepository } from "./tauri-placement-repository";
import { TauriProgressRepository } from "./tauri-progress-repository";
import { TauriReportRepository } from "./tauri-report-repository";
import { TauriStudentRepository } from "./tauri-student-repository";
import { TauriSystemRepository } from "./tauri-system-repository";
import { TauriWorksheetRepository } from "./tauri-worksheet-repository";

export * from "./backup-repository";
export * from "./block-repository";
export * from "./catalog-repository";
export * from "./daily-repository";
export * from "./panel-repository";
export * from "./placement-repository";
export * from "./progress-repository";
export * from "./report-repository";
export * from "./student-repository";
export * from "./system-repository";
export * from "./tauri-backup-repository";
export * from "./tauri-block-repository";
export * from "./tauri-catalog-repository";
export * from "./tauri-daily-repository";
export * from "./tauri-panel-repository";
export * from "./tauri-placement-repository";
export * from "./tauri-progress-repository";
export * from "./tauri-report-repository";
export * from "./tauri-student-repository";
export * from "./tauri-system-repository";
export * from "./tauri-worksheet-repository";
export * from "./types";
export * from "./worksheet-repository";

let cachedSystemRepository: SystemRepository | null = null;
let cachedStudentRepository: StudentRepository | null = null;
let cachedProgressRepository: ProgressRepository | null = null;
let cachedBlockRepository: BlockRepository | null = null;
let cachedPlacementRepository: PlacementRepository | null = null;
let cachedDailyRepository: DailyRepository | null = null;
let cachedWorksheetRepository: WorksheetRepository | null = null;
let cachedBackupRepository: BackupRepository | null = null;
let cachedPanelRepository: PanelRepository | null = null;
let cachedReportRepository: ReportRepository | null = null;
let cachedCatalogRepository: CatalogRepository | null = null;

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window ||
      "__TAURI__" in window ||
      Boolean((window as unknown as { isTauri?: boolean }).isTauri))
  );
}

function desktopOnlyError(): Error {
  return new Error(
    "[Degrau] Execute o aplicativo desktop Degrau. O acesso direto via navegador em produção não é suportado.",
  );
}

export function getSystemRepository(): SystemRepository {
  if (cachedSystemRepository) {
    return cachedSystemRepository;
  }
  if (isTauriRuntime()) {
    cachedSystemRepository = new TauriSystemRepository();
    return cachedSystemRepository;
  }
  if (import.meta.env.DEV) {
    cachedSystemRepository = new MockSystemRepository();
    return cachedSystemRepository;
  }
  throw desktopOnlyError();
}

export function setSystemRepository(repo: SystemRepository | null): void {
  cachedSystemRepository = repo;
}

export function getStudentRepository(): StudentRepository {
  if (cachedStudentRepository) {
    return cachedStudentRepository;
  }
  if (isTauriRuntime()) {
    cachedStudentRepository = new TauriStudentRepository();
    return cachedStudentRepository;
  }
  if (import.meta.env.DEV) {
    cachedStudentRepository = new MockStudentRepository();
    return cachedStudentRepository;
  }
  throw desktopOnlyError();
}

export function setStudentRepository(repo: StudentRepository | null): void {
  cachedStudentRepository = repo;
}

export function getProgressRepository(): ProgressRepository {
  if (cachedProgressRepository) {
    return cachedProgressRepository;
  }
  if (isTauriRuntime()) {
    cachedProgressRepository = new TauriProgressRepository();
    return cachedProgressRepository;
  }
  if (import.meta.env.DEV) {
    cachedProgressRepository = new MockProgressRepository();
    return cachedProgressRepository;
  }
  throw desktopOnlyError();
}

export function setProgressRepository(repo: ProgressRepository | null): void {
  cachedProgressRepository = repo;
}

export function getBlockRepository(): BlockRepository {
  if (cachedBlockRepository) {
    return cachedBlockRepository;
  }
  if (isTauriRuntime()) {
    cachedBlockRepository = new TauriBlockRepository();
    return cachedBlockRepository;
  }
  if (import.meta.env.DEV) {
    cachedBlockRepository = new MockBlockRepository();
    return cachedBlockRepository;
  }
  throw desktopOnlyError();
}

export function setBlockRepository(repo: BlockRepository | null): void {
  cachedBlockRepository = repo;
}

export function getPlacementRepository(): PlacementRepository {
  if (cachedPlacementRepository) {
    return cachedPlacementRepository;
  }
  if (isTauriRuntime()) {
    cachedPlacementRepository = new TauriPlacementRepository();
    return cachedPlacementRepository;
  }
  if (import.meta.env.DEV) {
    cachedPlacementRepository = new MockPlacementRepository();
    return cachedPlacementRepository;
  }
  throw desktopOnlyError();
}

export function setPlacementRepository(repo: PlacementRepository | null): void {
  cachedPlacementRepository = repo;
}

export function getDailyRepository(): DailyRepository {
  if (cachedDailyRepository) {
    return cachedDailyRepository;
  }
  if (isTauriRuntime()) {
    cachedDailyRepository = new TauriDailyRepository();
    return cachedDailyRepository;
  }
  if (import.meta.env.DEV) {
    cachedDailyRepository = new MockDailyRepository();
    return cachedDailyRepository;
  }
  throw desktopOnlyError();
}

export function setDailyRepository(repo: DailyRepository | null): void {
  cachedDailyRepository = repo;
}

export function getWorksheetRepository(): WorksheetRepository {
  if (cachedWorksheetRepository) {
    return cachedWorksheetRepository;
  }
  if (isTauriRuntime()) {
    cachedWorksheetRepository = new TauriWorksheetRepository();
    return cachedWorksheetRepository;
  }
  if (import.meta.env.DEV) {
    cachedWorksheetRepository = new MockWorksheetRepository();
    return cachedWorksheetRepository;
  }
  throw desktopOnlyError();
}

export function setWorksheetRepository(repo: WorksheetRepository | null): void {
  cachedWorksheetRepository = repo;
}

export function getBackupRepository(): BackupRepository {
  if (cachedBackupRepository) {
    return cachedBackupRepository;
  }
  if (isTauriRuntime()) {
    cachedBackupRepository = new TauriBackupRepository();
    return cachedBackupRepository;
  }
  if (import.meta.env.DEV) {
    cachedBackupRepository = new MockBackupRepository();
    return cachedBackupRepository;
  }
  throw desktopOnlyError();
}

export function setBackupRepository(repo: BackupRepository | null): void {
  cachedBackupRepository = repo;
}

export function getPanelRepository(): PanelRepository {
  if (cachedPanelRepository) {
    return cachedPanelRepository;
  }
  if (isTauriRuntime()) {
    cachedPanelRepository = new TauriPanelRepository();
    return cachedPanelRepository;
  }
  if (import.meta.env.DEV) {
    cachedPanelRepository = new MockPanelRepository();
    return cachedPanelRepository;
  }
  throw desktopOnlyError();
}

export function setPanelRepository(repo: PanelRepository | null): void {
  cachedPanelRepository = repo;
}

export function getReportRepository(): ReportRepository {
  if (cachedReportRepository) {
    return cachedReportRepository;
  }
  if (isTauriRuntime()) {
    cachedReportRepository = new TauriReportRepository();
    return cachedReportRepository;
  }
  if (import.meta.env.DEV) {
    cachedReportRepository = new MockReportRepository();
    return cachedReportRepository;
  }
  throw desktopOnlyError();
}

export function setReportRepository(repo: ReportRepository | null): void {
  cachedReportRepository = repo;
}

export function getCatalogRepository(): CatalogRepository {
  if (cachedCatalogRepository) {
    return cachedCatalogRepository;
  }
  if (isTauriRuntime()) {
    cachedCatalogRepository = new TauriCatalogRepository();
    return cachedCatalogRepository;
  }
  if (import.meta.env.DEV) {
    cachedCatalogRepository = new MockCatalogRepository();
    return cachedCatalogRepository;
  }
  throw desktopOnlyError();
}

export function setCatalogRepository(repo: CatalogRepository | null): void {
  cachedCatalogRepository = repo;
}
