import type {
  PanelStatus,
  PanelUnlockResult,
  PinResetResult,
  PinSetupResult,
  StudentPacePercent,
  Track,
  TrackStatusItem,
} from "./types";

export interface PanelRepository {
  getPanelStatus(): Promise<PanelStatus>;
  setupParentPin(pin: string, pinConfirm: string): Promise<PinSetupResult>;
  unlockParentPanel(pin: string): Promise<PanelUnlockResult>;
  lockParentPanel(token: string): Promise<void>;
  changeParentPin(
    token: string,
    currentPin: string,
    newPin: string,
  ): Promise<PinSetupResult>;
  resetParentPin(recoveryCode: string, newPin: string): Promise<PinResetResult>;
  getStudentPace(token: string, studentId: string): Promise<StudentPacePercent>;
  setStudentPace(
    token: string,
    studentId: string,
    percent: StudentPacePercent,
  ): Promise<StudentPacePercent>;
  setTrackUnlocked(
    token: string,
    studentId: string,
    track: Track,
    unlocked: boolean,
  ): Promise<TrackStatusItem>;
}
