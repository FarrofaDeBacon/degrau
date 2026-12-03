import type {
  AnswerKind,
  BlockResultRecord,
  CreateStudentInput,
  Outcome,
  ProgressState,
  ReviewItem,
  StartedBlock,
  StartedQuestion,
  Student,
  StudentProgressOverview,
  SubmittedAnswerInput,
  SubmittedBlock,
  Track,
  TrackProgressSummary,
} from "./types";

const TRACKS: Track[] = [
  "addition",
  "subtraction",
  "multiplication",
  "division",
];

const TRACK_MAX_STAGE: Record<Track, number> = {
  addition: 9,
  subtraction: 9,
  multiplication: 7,
  division: 5,
};

interface MockQuestionInternal {
  position: number;
  prompt: string;
  answerKind: AnswerKind;
  expectedDisplay: string;
  check: (given: string) => boolean;
}

interface MockPendingBlock {
  blockId: string;
  studentId: string;
  initialState: ProgressState;
  questions: MockQuestionInternal[];
  seed: number;
}

const students: Student[] = [];
const progressMap = new Map<string, ProgressState>();
const lastBlockMap = new Map<string, BlockResultRecord>();
const pendingBlocks = new Map<string, MockPendingBlock>();
let nextIdCounter = 1;

function nextMockUuid(): string {
  const hex = (nextIdCounter++).toString(16).padStart(12, "0");
  return `01950000-0000-7000-8000-${hex}`;
}

export function resetMockBackendState(): void {
  students.length = 0;
  progressMap.clear();
  lastBlockMap.clear();
  pendingBlocks.clear();
  nextIdCounter = 1;
}

function progressKey(studentId: string, track: Track): string {
  return `${studentId}:${track}`;
}

function parseStageNumber(stageId: string): number {
  const parts = stageId.split(".");
  return Number.parseInt(parts[1] ?? "1", 10);
}

function formatStageId(track: Track, num: number): string {
  return `${track}.${String(num).padStart(2, "0")}`;
}

function goalSecondsFor(track: Track, num: number, tightened: boolean): number {
  let initial = 12;
  if (
    (track === "addition" || track === "subtraction") &&
    num >= 5 &&
    num <= 8
  ) {
    initial = 20;
  } else if ((track === "addition" || track === "subtraction") && num === 9) {
    initial = 35;
  } else if (track === "multiplication" && num === 6) {
    initial = 20;
  } else if (track === "multiplication" && num === 7) {
    initial = 35;
  } else if (track === "division" && (num === 2 || num === 3)) {
    initial = 20;
  } else if (track === "division" && (num === 4 || num === 5)) {
    initial = 35;
  }
  return tightened ? Math.floor((initial * 8 + 5) / 10) : initial;
}

function checkIntAnswer(expected: number, given: string): boolean {
  const trimmed = given.trim();
  if (!/^\d+$/.test(trimmed)) return false;
  return Number.parseInt(trimmed, 10) === expected;
}

function checkRemainderAnswer(
  quotient: number,
  remainder: number,
  given: string,
): boolean {
  const match = /^\s*(\d+)\s*[rR]\s*(\d+)\s*$/.exec(given);
  if (!match) return false;
  return (
    Number.parseInt(match[1], 10) === quotient &&
    Number.parseInt(match[2], 10) === remainder
  );
}

function generateMockQuestions(
  track: Track,
  stageNum: number,
): MockQuestionInternal[] {
  const out: MockQuestionInternal[] = [];
  for (let i = 0; i < 20; i++) {
    const pos = i + 1;
    if (track === "addition") {
      const a = stageNum === 1 ? (i % 4) + 1 : 2 + (i % 7);
      const b = stageNum === 1 ? 1 : 1 + ((i * 2) % 3);
      const ans = a + b;
      out.push({
        position: pos,
        prompt: `${a} + ${b}`,
        answerKind: "integer",
        expectedDisplay: String(ans),
        check: (g) => checkIntAnswer(ans, g),
      });
    } else if (track === "subtraction") {
      const a = 3 + (i % 7);
      const b = 1 + (i % 2);
      const ans = a - b;
      out.push({
        position: pos,
        prompt: `${a} \u2212 ${b}`,
        answerKind: "integer",
        expectedDisplay: String(ans),
        check: (g) => checkIntAnswer(ans, g),
      });
    } else if (track === "multiplication") {
      const table = [2, 5, 10][i % 3];
      const other = (i % 10) + 1;
      const ans = table * other;
      out.push({
        position: pos,
        prompt: `${table} \u00D7 ${other}`,
        answerKind: "integer",
        expectedDisplay: String(ans),
        check: (g) => checkIntAnswer(ans, g),
      });
    } else if (stageNum === 3 || stageNum === 5) {
      const divisor = stageNum === 3 ? 2 + (i % 7) : 11 + (i % 9);
      const quotient = 2 + (i % 5);
      const remainder = 1 + (i % (divisor - 1));
      const dividend = divisor * quotient + remainder;
      out.push({
        position: pos,
        prompt: `${dividend} \u00F7 ${divisor}`,
        answerKind: "quotient_remainder",
        expectedDisplay: `${quotient} r ${remainder}`,
        check: (g) => checkRemainderAnswer(quotient, remainder, g),
      });
    } else {
      const divisor = 2 + (i % 8);
      const quotient = (i % 10) + 1;
      const dividend = divisor * quotient;
      out.push({
        position: pos,
        prompt: `${dividend} \u00F7 ${divisor}`,
        answerKind: "integer",
        expectedDisplay: String(quotient),
        check: (g) => checkIntAnswer(quotient, g),
      });
    }
  }
  return out;
}

export function mockListStudents(): Student[] {
  return students
    .filter((s) => s.active && s.deleted_at === null)
    .sort((a, b) => a.name.localeCompare(b.name, "pt-BR"));
}

export function mockCreateStudent(input: CreateStudentInput): Student {
  const trimmed = input.name.trim();
  if (!trimmed || trimmed.length > 80) {
    throw new Error("O nome do aluno deve ter entre 1 e 80 caracteres.");
  }
  if (
    students.some(
      (s) =>
        s.deleted_at === null && s.name.toLowerCase() === trimmed.toLowerCase(),
    )
  ) {
    throw new Error("Já existe um aluno cadastrado com esse nome.");
  }
  const now = new Date().toISOString();
  const created: Student = {
    id: nextMockUuid(),
    name: trimmed,
    birth_year: input.birth_year ?? null,
    active: true,
    created_at: now,
    updated_at: now,
    deleted_at: null,
  };
  students.push(created);
  return created;
}

function getOrInitialState(studentId: string, track: Track): ProgressState {
  const existing = progressMap.get(progressKey(studentId, track));
  if (existing) return existing;
  return {
    track,
    current_stage: formatStageId(track, 1),
    consecutive_approvals: 0,
    time_goal_tightened: false,
    placed_by_placement: false,
  };
}

export function mockGetProgress(studentId: string): StudentProgressOverview {
  const found = students.find(
    (s) => s.id === studentId && s.active && s.deleted_at === null,
  );
  if (!found) {
    throw new Error("Aluno não encontrado.");
  }

  const tracks: TrackProgressSummary[] = TRACKS.map((track) => {
    const state = getOrInitialState(studentId, track);
    const lastBlock = lastBlockMap.get(progressKey(studentId, track)) ?? null;
    const isLast =
      parseStageNumber(state.current_stage) === TRACK_MAX_STAGE[track];
    const trackCompleted =
      isLast &&
      lastBlock !== null &&
      lastBlock.stage_id === state.current_stage &&
      lastBlock.outcome === "advance";

    return {
      track,
      current_stage: state.current_stage,
      consecutive_approvals: state.consecutive_approvals,
      time_goal_tightened: state.time_goal_tightened,
      placed_by_placement: state.placed_by_placement,
      track_completed: trackCompleted,
      last_block: lastBlock,
    };
  });

  return { student_id: studentId, tracks };
}

export function mockStartBlock(studentId: string, track: Track): StartedBlock {
  const found = students.find(
    (s) => s.id === studentId && s.active && s.deleted_at === null,
  );
  if (!found) {
    throw new Error("Aluno não encontrado.");
  }

  const initialState = getOrInitialState(studentId, track);
  const stageNum = parseStageNumber(initialState.current_stage);
  const internalQuestions = generateMockQuestions(track, stageNum);
  const blockId = nextMockUuid();

  const answerFormats: AnswerKind[] = [];
  const questions: StartedQuestion[] = internalQuestions.map((q) => {
    if (!answerFormats.includes(q.answerKind)) {
      answerFormats.push(q.answerKind);
    }
    return {
      position: q.position,
      prompt: q.prompt,
      answer_kind: q.answerKind,
    };
  });

  pendingBlocks.set(blockId, {
    blockId,
    studentId,
    initialState,
    questions: internalQuestions,
    seed: nextIdCounter,
  });

  return {
    block_id: blockId,
    stage_id: initialState.current_stage,
    question_count: 20,
    answer_formats: answerFormats,
    questions,
  };
}

export function mockSubmitBlock(
  blockId: string,
  answers: SubmittedAnswerInput[],
): SubmittedBlock {
  if (answers.length !== 20) {
    throw new Error(
      `O bloco exige exatamente 20 respostas, mas recebeu ${answers.length}.`,
    );
  }
  const seen = new Set<number>();
  const ordered = new Map<number, SubmittedAnswerInput>();
  for (const ans of answers) {
    if (ans.position < 1 || ans.position > 20 || seen.has(ans.position)) {
      throw new Error(
        `Posição de questão inválida ou duplicada: ${ans.position}`,
      );
    }
    seen.add(ans.position);
    ordered.set(ans.position, ans);
  }

  const pending = pendingBlocks.get(blockId);
  if (!pending) {
    throw new Error("Bloco desconhecido ou já submetido.");
  }
  pendingBlocks.delete(blockId);

  let correctCount = 0;
  let totalMs = 0;
  const review: ReviewItem[] = [];

  for (const q of pending.questions) {
    const ans = ordered.get(q.position);
    const given = ans?.given_answer ?? "";
    const cappedMs = Math.min(Math.max(0, ans?.elapsed_ms ?? 0), 120_000);
    totalMs += cappedMs;

    if (q.check(given)) {
      correctCount += 1;
    } else {
      review.push({
        position: q.position,
        prompt: q.prompt,
        expected_display: q.expectedDisplay,
        given_answer: given.trim(),
      });
    }
  }

  const totalSeconds = Math.floor((totalMs + 500) / 1000);
  const stageNum = parseStageNumber(pending.initialState.current_stage);
  const goalSeconds = goalSecondsFor(
    pending.initialState.track,
    stageNum,
    pending.initialState.time_goal_tightened,
  );
  const accuracyPercent = Math.floor((correctCount * 100) / 20);
  const avgMillis = Math.floor((totalSeconds * 1000) / 20);

  const ok90 = correctCount * 100 >= 90 * 20;
  const ok80 = correctCount * 100 >= 80 * 20;
  const timeOk = totalSeconds <= goalSeconds * 20;

  let outcome: Outcome;
  if (ok90 && timeOk) {
    outcome = "advance";
  } else if (ok90 || ok80 || stageNum === 1) {
    outcome = "repeat";
  } else {
    outcome = "regress";
  }

  const maxStage = TRACK_MAX_STAGE[pending.initialState.track];
  let nextStage = pending.initialState.current_stage;
  let trackCompleted = false;
  let consecutiveApprovals = pending.initialState.consecutive_approvals;
  let tightened = pending.initialState.time_goal_tightened;

  if (outcome === "advance") {
    consecutiveApprovals += 1;
    tightened = tightened || consecutiveApprovals >= 3;
    if (stageNum >= maxStage) {
      trackCompleted = true;
    } else {
      nextStage = formatStageId(pending.initialState.track, stageNum + 1);
    }
  } else if (outcome === "repeat") {
    consecutiveApprovals = 0;
  } else {
    nextStage = formatStageId(
      pending.initialState.track,
      Math.max(1, stageNum - 1),
    );
    consecutiveApprovals = 0;
    tightened = false;
  }

  const newState: ProgressState = {
    track: pending.initialState.track,
    current_stage: nextStage,
    consecutive_approvals: consecutiveApprovals,
    time_goal_tightened: tightened,
    placed_by_placement: pending.initialState.placed_by_placement,
  };

  const now = new Date().toISOString();
  progressMap.set(
    progressKey(pending.studentId, pending.initialState.track),
    newState,
  );
  lastBlockMap.set(progressKey(pending.studentId, pending.initialState.track), {
    id: nextMockUuid(),
    student_id: pending.studentId,
    track: pending.initialState.track,
    stage_id: pending.initialState.current_stage,
    origin: "screen",
    session_id: null,
    worksheet_id: null,
    seed: String(pending.seed),
    question_count: 20,
    correct_count: correctCount,
    total_seconds: totalSeconds,
    avg_seconds_per_question: Math.floor(totalSeconds / 20),
    outcome,
    engine_version: 1,
    created_at: now,
    updated_at: now,
    deleted_at: null,
  });

  return {
    evaluation: {
      accuracy_percent: accuracyPercent,
      avg_millis_per_question: avgMillis,
      goal_seconds: goalSeconds,
      outcome,
      next_stage: nextStage,
      track_completed: trackCompleted,
      new_state: newState,
    },
    review,
  };
}
