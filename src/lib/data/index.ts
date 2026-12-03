import type { BlockRepository } from "./block-repository";
import { MockBlockRepository } from "./mock-block-repository";
import { MockProgressRepository } from "./mock-progress-repository";
import { MockStudentRepository } from "./mock-student-repository";
import { MockSystemRepository } from "./mock-system-repository";
import type { ProgressRepository } from "./progress-repository";
import type { StudentRepository } from "./student-repository";
import type { SystemRepository } from "./system-repository";
import { TauriBlockRepository } from "./tauri-block-repository";
import { TauriProgressRepository } from "./tauri-progress-repository";
import { TauriStudentRepository } from "./tauri-student-repository";
import { TauriSystemRepository } from "./tauri-system-repository";

export * from "./block-repository";
export * from "./progress-repository";
export * from "./student-repository";
export * from "./system-repository";
export * from "./tauri-block-repository";
export * from "./tauri-progress-repository";
export * from "./tauri-student-repository";
export * from "./tauri-system-repository";
export * from "./types";

let cachedSystemRepository: SystemRepository | null = null;
let cachedStudentRepository: StudentRepository | null = null;
let cachedProgressRepository: ProgressRepository | null = null;
let cachedBlockRepository: BlockRepository | null = null;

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
