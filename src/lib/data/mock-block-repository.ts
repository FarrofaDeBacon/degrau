import type { BlockRepository } from "./block-repository";
import { mockStartBlock, mockSubmitBlock } from "./mock-backend";
import type {
  StartedBlock,
  SubmittedAnswerInput,
  SubmittedBlock,
  Track,
} from "./types";

export class MockBlockRepository implements BlockRepository {
  async startBlock(
    studentId: string,
    track: Track,
    tzOffsetMinutes: number,
  ): Promise<StartedBlock> {
    return mockStartBlock(studentId, track, tzOffsetMinutes);
  }

  async submitBlock(
    blockId: string,
    answers: SubmittedAnswerInput[],
  ): Promise<SubmittedBlock> {
    return mockSubmitBlock(blockId, answers);
  }
}
