import { invoke } from "@tauri-apps/api/core";
import type { SystemRepository } from "./system-repository";
import type { AppStatus, SetSettingInput, Setting } from "./types";

export class TauriSystemRepository implements SystemRepository {
  async getAppStatus(): Promise<AppStatus> {
    return invoke<AppStatus>("get_app_status");
  }

  async getSetting(key: string): Promise<Setting | null> {
    return invoke<Setting | null>("get_setting", { payload: { key } });
  }

  async setSetting(input: SetSettingInput): Promise<Setting> {
    return invoke<Setting>("set_setting", { payload: input });
  }
}
