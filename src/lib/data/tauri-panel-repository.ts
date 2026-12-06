import { invoke } from "@tauri-apps/api/core";
import type { PanelRepository } from "./panel-repository";
import {
  extractPanelLockedSeconds,
  isPanelSessionExpiredError,
  PanelLockedError,
  PanelSessionExpiredError,
  type PanelStatus,
  type PanelUnlockResult,
  type PinResetResult,
  type PinSetupResult,
  type StudentPacePercent,
  type Track,
  type TrackStatusItem,
} from "./types";

function mapPanelError(err: unknown): Error {
  if (isPanelSessionExpiredError(err)) {
    return new PanelSessionExpiredError(
      err instanceof Error ? err.message : String(err),
    );
  }
  const lockedSeconds = extractPanelLockedSeconds(err);
  if (lockedSeconds !== null) {
    return new PanelLockedError(
      lockedSeconds,
      err instanceof Error ? err.message : String(err),
    );
  }
  return err instanceof Error ? err : new Error(String(err));
}

export class TauriPanelRepository implements PanelRepository {
  async getPanelStatus(): Promise<PanelStatus> {
    try {
      return await invoke<PanelStatus>("get_panel_status");
    } catch (err) {
      throw mapPanelError(err);
    }
  }

  async setupParentPin(
    pin: string,
    pinConfirm: string,
  ): Promise<PinSetupResult> {
    try {
      return await invoke<PinSetupResult>("setup_parent_pin", {
        payload: { pin, pin_confirm: pinConfirm },
      });
    } catch (err) {
      throw mapPanelError(err);
    }
  }

  async unlockParentPanel(pin: string): Promise<PanelUnlockResult> {
    try {
      return await invoke<PanelUnlockResult>("unlock_parent_panel", {
        payload: { pin },
      });
    } catch (err) {
      throw mapPanelError(err);
    }
  }

  async lockParentPanel(token: string): Promise<void> {
    try {
      await invoke("lock_parent_panel", { payload: { token } });
    } catch (err) {
      throw mapPanelError(err);
    }
  }

  async changeParentPin(
    token: string,
    currentPin: string,
    newPin: string,
  ): Promise<PinSetupResult> {
    try {
      return await invoke<PinSetupResult>("change_parent_pin", {
        payload: { token, current_pin: currentPin, new_pin: newPin },
      });
    } catch (err) {
      throw mapPanelError(err);
    }
  }

  async resetParentPin(
    recoveryCode: string,
    newPin: string,
  ): Promise<PinResetResult> {
    try {
      return await invoke<PinResetResult>("reset_parent_pin", {
        payload: { recovery_code: recoveryCode, new_pin: newPin },
      });
    } catch (err) {
      throw mapPanelError(err);
    }
  }

  async getStudentPace(
    token: string,
    studentId: string,
  ): Promise<StudentPacePercent> {
    try {
      return await invoke<StudentPacePercent>("get_student_pace", {
        payload: { token, student_id: studentId },
      });
    } catch (err) {
      throw mapPanelError(err);
    }
  }

  async setStudentPace(
    token: string,
    studentId: string,
    percent: StudentPacePercent,
  ): Promise<StudentPacePercent> {
    try {
      return await invoke<StudentPacePercent>("set_student_pace", {
        payload: { token, student_id: studentId, percent },
      });
    } catch (err) {
      throw mapPanelError(err);
    }
  }

  async setTrackUnlocked(
    token: string,
    studentId: string,
    track: Track,
    unlocked: boolean,
  ): Promise<TrackStatusItem> {
    try {
      return await invoke<TrackStatusItem>("set_track_unlocked", {
        payload: { token, student_id: studentId, track, unlocked },
      });
    } catch (err) {
      throw mapPanelError(err);
    }
  }
}
