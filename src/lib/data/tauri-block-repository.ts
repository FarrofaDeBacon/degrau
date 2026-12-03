import { invoke } from "@tauri-apps/api/core";
import type { BlockRepository } from "./block-repository";
import type {
  StartedBlock,
  SubmittedAnswerInput,
  SubmittedBlock,
  Track,
} from "./types";

export class TauriBlockRepository implements BlockRepository {
  async startBlock(
    studentId: string,
    track: Track,
    tzOffsetMinutes: number,
  ): Promise<StartedBlock> {
    return invoke<StartedBlock>("start_block", {
      payload: {
        student_id: studentId,
        track,
        tz_offset_minutes: tzOffsetMinutes,
      },
    });
  }

  async submitBlock(
    blockId: string,
    answers: SubmittedAnswerInput[],
  ): Promise<SubmittedBlock> {
    return invoke<SubmittedBlock>("submit_block", {
      payload: { block_id: blockId, answers },
    });
  }
}
