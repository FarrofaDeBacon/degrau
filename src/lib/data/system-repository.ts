import type { AppStatus, SetSettingInput, Setting } from "./types";

export interface SystemRepository {
  getAppStatus(): Promise<AppStatus>;
  getSetting(key: string): Promise<Setting | null>;
  setSetting(input: SetSettingInput): Promise<Setting>;
}
