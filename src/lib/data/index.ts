import { MockSystemRepository } from "./mock-system-repository";
import type { SystemRepository } from "./system-repository";
import { TauriSystemRepository } from "./tauri-system-repository";

export * from "./system-repository";
export * from "./tauri-system-repository";
export * from "./types";

let cachedSystemRepository: SystemRepository | null = null;

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window ||
      "__TAURI__" in window ||
      Boolean((window as unknown as { isTauri?: boolean }).isTauri))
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

  throw new Error(
    "[Degrau] Execute o aplicativo desktop Degrau. O acesso direto via navegador em produção não é suportado.",
  );
}

export function setSystemRepository(repo: SystemRepository | null): void {
  cachedSystemRepository = repo;
}
