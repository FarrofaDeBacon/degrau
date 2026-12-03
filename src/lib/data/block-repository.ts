import type {
  StartedBlock,
  SubmittedAnswerInput,
  SubmittedBlock,
  Track,
} from "./types";

export interface BlockRepository {
  startBlock(
    studentId: string,
    track: Track,
    tzOffsetMinutes: number,
  ): Promise<StartedBlock>;
  submitBlock(
    blockId: string,
    answers: SubmittedAnswerInput[],
  ): Promise<SubmittedBlock>;
}
