import type { PanelRepository } from "./panel-repository";
import { mockSetTrackUnlocked } from "./mock-backend";
import {
  PanelLockedError,
  PanelSessionExpiredError,
  ParentSessionRequiredError,
  type PanelStatus,
  type PanelUnlockResult,
  type PinResetResult,
  type PinSetupResult,
  type StudentPacePercent,
  type Track,
  type TrackStatusItem,
} from "./types";

const IDLE_TIMEOUT_SECONDS = 600;
const RECOVERY_CODES = [
  "A7K3-M9P2-X4Q8",
  "B8N4-Q6R2-Y5W9",
  "C9P5-S7T3-Z2V6",
  "D2H6-U8W4-F3J7",
];

export interface MockPanelScenario {
  pinConfigured?: boolean;
  pin?: string | null;
  recoveryCode?: string | null;
  failures?: number;
  lockedSeconds?: number;
  idleTimeoutSeconds?: number;
}

interface MockPanelInternalState {
  pinConfigured: boolean;
  pin: string | null;
  recoveryCode: string | null;
  failures: number;
  lockedUntilMs: number | null;
  activeToken: string | null;
  lastUsedMs: number | null;
  idleTimeoutSeconds: number;
  clockOffsetMs: number;
  tokenSeq: number;
  recoverySeq: number;
  studentPaces: Map<string, StudentPacePercent>;
}

const DEFAULT_STATE = (): MockPanelInternalState => ({
  pinConfigured: false,
  pin: null,
  recoveryCode: null,
  failures: 0,
  lockedUntilMs: null,
  activeToken: null,
  lastUsedMs: null,
  idleTimeoutSeconds: IDLE_TIMEOUT_SECONDS,
  clockOffsetMs: 0,
  tokenSeq: 1,
  recoverySeq: 0,
  studentPaces: new Map<string, StudentPacePercent>(),
});

let state: MockPanelInternalState = DEFAULT_STATE();

declare global {
  interface Window {
    __DEGRAU_MOCK_PANEL__?: {
      configure: (scenario: MockPanelScenario) => void;
      advanceSeconds: (seconds: number) => void;
      getLastRecoveryCode: () => string | null;
      reset: () => void;
    };
  }
}

function nowMs(): number {
  return Date.now() + state.clockOffsetMs;
}

function validatePin(pin: string): void {
  if (!/^\d{4,6}$/.test(pin)) {
    throw new Error("O PIN deve conter de 4 a 6 dígitos numéricos.");
  }
}

function normalizeRecoveryCode(raw: string): string {
  return raw.trim().toUpperCase().replace(/[\s-]/g, "");
}

function nextRecoveryCode(): string {
  let code = RECOVERY_CODES[state.recoverySeq % RECOVERY_CODES.length];
  state.recoverySeq += 1;
  if (state.recoveryCode && code === state.recoveryCode) {
    code = RECOVERY_CODES[state.recoverySeq % RECOVERY_CODES.length];
    state.recoverySeq += 1;
  }
  return code;
}

function nextSessionToken(): string {
  const seq = String(state.tokenSeq++).padStart(8, "0");
  return `mock-panel-token-${seq}`;
}

function lockedSecondsRemaining(): number {
  if (state.lockedUntilMs === null) return 0;
  const diff = state.lockedUntilMs - nowMs();
  if (diff <= 0) {
    state.lockedUntilMs = null;
    return 0;
  }
  return Math.ceil(diff / 1000);
}

function lockoutDurationForFailures(failures: number): number | null {
  if (failures <= 4) return null;
  if (failures === 5) return 60;
  if (failures === 6) return 300;
  if (failures === 7) return 900;
  return 3600;
}

function recordFailure(): number | null {
  state.failures += 1;
  const duration = lockoutDurationForFailures(state.failures);
  if (duration !== null) {
    state.lockedUntilMs = nowMs() + duration * 1000;
  }
  return duration;
}

export function validateMockPanelToken(token: string): void {
  const trimmed = token.trim();
  if (
    !trimmed ||
    state.activeToken === null ||
    state.activeToken !== trimmed ||
    state.lastUsedMs === null
  ) {
    throw new PanelSessionExpiredError();
  }
  const elapsedSeconds = (nowMs() - state.lastUsedMs) / 1000;
  if (elapsedSeconds >= state.idleTimeoutSeconds) {
    state.activeToken = null;
    state.lastUsedMs = null;
    throw new PanelSessionExpiredError();
  }
  state.lastUsedMs = nowMs();
}

export function requireMockParentSessionIfPinConfigured(
  panelToken?: string | null,
): void {
  if (!state.pinConfigured) {
    return;
  }
  if (!panelToken || !panelToken.trim()) {
    throw new ParentSessionRequiredError();
  }
  validateMockPanelToken(panelToken);
}

export function configureMockPanelState(scenario: MockPanelScenario): void {
  if (scenario.pinConfigured !== undefined) {
    state.pinConfigured = scenario.pinConfigured;
  }
  if (scenario.pin !== undefined) {
    state.pin = scenario.pin;
    state.pinConfigured = scenario.pin !== null;
  }
  if (scenario.recoveryCode !== undefined) {
    state.recoveryCode = scenario.recoveryCode;
  }
  if (scenario.failures !== undefined) {
    state.failures = scenario.failures;
  }
  if (scenario.lockedSeconds !== undefined) {
    state.lockedUntilMs =
      scenario.lockedSeconds > 0
        ? nowMs() + scenario.lockedSeconds * 1000
        : null;
  }
  if (scenario.idleTimeoutSeconds !== undefined) {
    state.idleTimeoutSeconds = scenario.idleTimeoutSeconds;
  }
}

export function advanceMockPanelClockSeconds(seconds: number): void {
  state.clockOffsetMs += seconds * 1000;
}

export function getLastMockRecoveryCode(): string | null {
  return state.recoveryCode;
}

export function resetMockPanelState(): void {
  state = DEFAULT_STATE();
}

function attachDevWindowBridge(): void {
  if (typeof window !== "undefined" && import.meta.env.DEV) {
    window.__DEGRAU_MOCK_PANEL__ = {
      configure: configureMockPanelState,
      advanceSeconds: advanceMockPanelClockSeconds,
      getLastRecoveryCode: getLastMockRecoveryCode,
      reset: resetMockPanelState,
    };
  }
}

export class MockPanelRepository implements PanelRepository {
  constructor() {
    attachDevWindowBridge();
  }

  async getPanelStatus(): Promise<PanelStatus> {
    return {
      pin_configured: state.pinConfigured,
      locked_until_seconds_remaining: lockedSecondsRemaining(),
    };
  }

  async setupParentPin(
    pin: string,
    pinConfirm: string,
  ): Promise<PinSetupResult> {
    if (state.pinConfigured) {
      throw new Error("O PIN do painel dos pais já está configurado.");
    }
    validatePin(pin);
    if (pin !== pinConfirm) {
      throw new Error("A confirmação do PIN não coincide.");
    }
    const recoveryCode = nextRecoveryCode();
    state.pinConfigured = true;
    state.pin = pin;
    state.recoveryCode = recoveryCode;
    state.failures = 0;
    state.lockedUntilMs = null;
    return { recovery_code: recoveryCode };
  }

  async unlockParentPanel(pin: string): Promise<PanelUnlockResult> {
    if (!state.pinConfigured || state.pin === null) {
      throw new Error("Configure um PIN antes de acessar o painel dos pais.");
    }
    const remaining = lockedSecondsRemaining();
    if (remaining > 0) {
      throw new PanelLockedError(remaining);
    }
    if (pin !== state.pin) {
      const lockout = recordFailure();
      if (lockout !== null) {
        throw new PanelLockedError(lockout);
      }
      throw new Error("PIN incorreto. Tente de novo.");
    }
    state.failures = 0;
    state.lockedUntilMs = null;
    const token = nextSessionToken();
    state.activeToken = token;
    state.lastUsedMs = nowMs();
    return {
      token,
      idle_timeout_seconds: state.idleTimeoutSeconds,
    };
  }

  async lockParentPanel(token: string): Promise<void> {
    if (state.activeToken === token.trim()) {
      state.activeToken = null;
      state.lastUsedMs = null;
    }
  }

  async changeParentPin(
    token: string,
    currentPin: string,
    newPin: string,
  ): Promise<PinSetupResult> {
    validateMockPanelToken(token);
    if (!state.pinConfigured || state.pin === null) {
      throw new Error("Configure um PIN antes de alterá-lo.");
    }
    const remaining = lockedSecondsRemaining();
    if (remaining > 0) {
      throw new PanelLockedError(remaining);
    }
    validatePin(newPin);
    if (currentPin !== state.pin) {
      const lockout = recordFailure();
      if (lockout !== null) {
        throw new PanelLockedError(lockout);
      }
      throw new Error("PIN atual incorreto. Tente de novo.");
    }
    const recoveryCode = nextRecoveryCode();
    state.pin = newPin;
    state.recoveryCode = recoveryCode;
    state.failures = 0;
    state.lockedUntilMs = null;
    state.activeToken = null;
    state.lastUsedMs = null;
    return { recovery_code: recoveryCode };
  }

  async resetParentPin(
    recoveryCode: string,
    newPin: string,
  ): Promise<PinResetResult> {
    if (!state.pinConfigured || state.recoveryCode === null) {
      throw new Error("Nenhum PIN configurado para recuperar.");
    }
    const remaining = lockedSecondsRemaining();
    if (remaining > 0) {
      throw new PanelLockedError(remaining);
    }
    validatePin(newPin);
    if (
      normalizeRecoveryCode(recoveryCode) !==
      normalizeRecoveryCode(state.recoveryCode)
    ) {
      const lockout = recordFailure();
      if (lockout !== null) {
        throw new PanelLockedError(lockout);
      }
      throw new Error(
        "Código de recuperação inválido. Confira e tente de novo.",
      );
    }
    const newRecovery = nextRecoveryCode();
    const token = nextSessionToken();
    state.pin = newPin;
    state.recoveryCode = newRecovery;
    state.failures = 0;
    state.lockedUntilMs = null;
    state.activeToken = token;
    state.lastUsedMs = nowMs();
    return {
      recovery_code: newRecovery,
      token,
      idle_timeout_seconds: state.idleTimeoutSeconds,
    };
  }

  async getStudentPace(
    token: string,
    studentId: string,
  ): Promise<StudentPacePercent> {
    validateMockPanelToken(token);
    return state.studentPaces.get(studentId) ?? 100;
  }

  async setStudentPace(
    token: string,
    studentId: string,
    percent: StudentPacePercent,
  ): Promise<StudentPacePercent> {
    validateMockPanelToken(token);
    if (![100, 125, 150, 200].includes(percent)) {
      throw new Error(
        `Ritmo de tempo inválido: ${percent}%. Valores aceitos: 100, 125, 150 ou 200.`,
      );
    }
    state.studentPaces.set(studentId, percent);
    return percent;
  }

  async setTrackUnlocked(
    token: string,
    studentId: string,
    track: Track,
    unlocked: boolean,
  ): Promise<TrackStatusItem> {
    validateMockPanelToken(token);
    return mockSetTrackUnlocked(studentId, track, unlocked);
  }
}
