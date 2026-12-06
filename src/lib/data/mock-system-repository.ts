import type { SystemRepository } from "./system-repository";
import type { AppStatus, SetSettingInput, Setting } from "./types";

const mockSettings = new Map<string, Setting>();

export function resetMockSystemState(): void {
  mockSettings.clear();
}

export class MockSystemRepository implements SystemRepository {
  async getAppStatus(): Promise<AppStatus> {
    const theme =
      mockSettings.get("ui.theme_preference")?.setting_value ?? null;
    return {
      app_version: "0.10.0-dev",
      database_ready: true,
      student_count: 0,
      theme_preference: theme,
    };
  }

  async getSetting(key: string): Promise<Setting | null> {
    const trimmed = key.trim();
    if (!trimmed) {
      throw new Error(
        "A chave de configuração deve ter entre 1 e 120 caracteres.",
      );
    }
    return mockSettings.get(trimmed) ?? null;
  }

  async setSetting(input: SetSettingInput): Promise<Setting> {
    const trimmed = input.key.trim();
    if (!trimmed || trimmed.length > 120) {
      throw new Error(
        "A chave de configuração deve ter entre 1 e 120 caracteres.",
      );
    }
    const now = new Date().toISOString();
    const existing = mockSettings.get(trimmed);
    const saved: Setting = {
      id: existing?.id ?? "01950000-0000-7000-8000-000000000001",
      setting_key: trimmed,
      setting_value: input.value,
      created_at: existing?.created_at ?? now,
      updated_at: now,
    };
    mockSettings.set(trimmed, saved);
    return saved;
  }
}
