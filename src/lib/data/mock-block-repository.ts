import { mockStartBlock, mockSubmitBlock } from "./mock-backend";
import type { BlockRepository } from "./block-repository";
import type {
  StartedBlock,
  SubmittedAnswerInput,
  SubmittedBlock,
  Track,
} from "./types";

export class MockBlockRepository implements BlockRepository {
  async startBlock(studentId: string, track: Track): Promise<StartedBlock> {
    return mockStartBlock(studentId, track);
  }

  async submitBlock(
    blockId: string,
    answers: SubmittedAnswerInput[],
  ): Promise<SubmittedBlock> {
    return mockSubmitBlock(blockId, answers);
  }
}
