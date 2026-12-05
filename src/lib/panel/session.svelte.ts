import type { ReportRangeDays } from "$lib/data";

class ParentPanelSessionStore {
  token = $state<string | null>(null);
  idleTimeoutSeconds = $state<number>(600);
  selectedStudentId = $state<string | null>(null);
  selectedRangeDays = $state<ReportRangeDays>(30);
  lastActivityAtMs = $state<number>(0);

  unlock(token: string, idleTimeoutSeconds: number): void {
    this.token = token;
    this.idleTimeoutSeconds = idleTimeoutSeconds;
    this.lastActivityAtMs = Date.now();
  }

  touch(): void {
    if (this.token !== null) {
      this.lastActivityAtMs = Date.now();
    }
  }

  clearToken(): void {
    this.token = null;
    this.lastActivityAtMs = 0;
  }

  resetAll(): void {
    this.token = null;
    this.idleTimeoutSeconds = 600;
    this.selectedStudentId = null;
    this.selectedRangeDays = 30;
    this.lastActivityAtMs = 0;
  }
}

export const panelSession = new ParentPanelSessionStore();
