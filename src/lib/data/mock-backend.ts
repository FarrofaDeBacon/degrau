import {
  ALL_TRACKS,
  type AnswerKind,
  type BlockResultRecord,
  type CreateStudentInput,
  type DailyPlan,
  type DailyPlanTrack,
  type Outcome,
  type PlacementStep,
  type ProgressState,
  type ReviewItem,
  type StartedBlock,
  type StartedQuestion,
  type Student,
  type StudentProgressOverview,
  type SubmittedAnswerInput,
  type SubmittedBlock,
  type Track,
  type TrackProgressSummary,
  type UpdateStudentInput,
} from "./types";

const TRACK_MAX_STAGE: Record<Track, number> = {
  addition: 9,
  subtraction: 9,
  multiplication: 7,
  division: 5,
};

const TRACK_FIXED_ORDER: Record<Track, number> = {
  addition: 0,
  subtraction: 1,
  multiplication: 2,
  division: 3,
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
  tzOffsetMinutes: number;
  initialState: ProgressState;
  questions: MockQuestionInternal[];
  seed: number;
}

interface MockPendingPlacement {
  placementId: string;
  studentId: string;
  track: Track;
  currentStageNum: number;
  lastMasteredNum: number | null;
  correctStreak: number;
  errorStreak: number;
  stageQuestionsCount: number;
  questionsAsked: number;
  stageQuestions: MockQuestionInternal[];
  stageIndex: number;
  questionNumber: number;
}

const students: Student[] = [];
const progressMap = new Map<string, ProgressState>();
const blocksHistory: BlockResultRecord[] = [];
const pendingBlocks = new Map<string, MockPendingBlock>();
const pendingPlacements = new Map<string, MockPendingPlacement>();
let currentStudentId: string | null = null;
let dailyBlockCount: 2 | 3 = 3;
let nextIdCounter = 1;

function nextMockUuid(): string {
  const hex = (nextIdCounter++).toString(16).padStart(12, "0");
  return `01950000-0000-7000-8000-${hex}`;
}

export function resetMockBackendState(): void {
  students.length = 0;
  progressMap.clear();
  blocksHistory.length = 0;
  pendingBlocks.clear();
  pendingPlacements.clear();
  currentStudentId = null;
  dailyBlockCount = 3;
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

function validateTzOffset(tzOffsetMinutes: number): void {
  if (
    !Number.isInteger(tzOffsetMinutes) ||
    tzOffsetMinutes < -840 ||
    tzOffsetMinutes > 840
  ) {
    throw new Error(
      `Deslocamento de fuso horário inválido: ${tzOffsetMinutes}.`,
    );
  }
}

function localDayFromUnix(
  unixSeconds: number,
  tzOffsetMinutes: number,
): number {
  validateTzOffset(tzOffsetMinutes);
  return Math.floor((unixSeconds + tzOffsetMinutes * 60) / 86_400);
}

function localDayFromIso(iso: string, tzOffsetMinutes: number): number {
  const unixSeconds = Math.floor(Date.parse(iso) / 1000);
  return localDayFromUnix(unixSeconds, tzOffsetMinutes);
}

function validateStudentName(raw: string): string {
  const trimmed = raw.trim();
  const chars = Array.from(trimmed);
  if (chars.length < 1 || chars.length > 40) {
    throw new Error("O nome do aluno deve ter entre 1 e 40 caracteres.");
  }
  for (const ch of chars) {
    const code = ch.codePointAt(0) ?? 0;
    if (code < 0x20 || (code >= 0x7f && code <= 0x9f)) {
      throw new Error(
        "O nome do aluno não pode conter caracteres de controle.",
      );
    }
  }
  return trimmed;
}

function validateBirthYear(birthYear?: number | null): number | null {
  if (birthYear === undefined || birthYear === null) return null;
  if (!Number.isInteger(birthYear) || birthYear < 2000 || birthYear > 2100) {
    throw new Error("Ano de nascimento deve estar entre 2000 e 2100.");
  }
  return birthYear;
}

function requireActiveStudent(studentId: string): Student {
  const found = students.find(
    (s) => s.id === studentId && s.active && s.deleted_at === null,
  );
  if (!found) {
    throw new Error("Aluno não encontrado.");
  }
  return found;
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
  count: number,
): MockQuestionInternal[] {
  const out: MockQuestionInternal[] = [];
  for (let i = 0; i < count; i++) {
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
  const trimmed = validateStudentName(input.name);
  const birthYear = validateBirthYear(input.birth_year);
  if (
    students.some(
      (s) =>
        s.active &&
        s.deleted_at === null &&
        s.name.toLowerCase() === trimmed.toLowerCase(),
    )
  ) {
    throw new Error("Já existe um aluno ativo cadastrado com esse nome.");
  }
  const now = new Date().toISOString();
  const created: Student = {
    id: nextMockUuid(),
    name: trimmed,
    birth_year: birthYear,
    active: true,
    created_at: now,
    updated_at: now,
    deleted_at: null,
  };
  students.push(created);
  return created;
}

export function mockUpdateStudent(input: UpdateStudentInput): Student {
  const existing = requireActiveStudent(input.id);
  const trimmed = validateStudentName(input.name);
  const birthYear = validateBirthYear(input.birth_year);
  if (
    students.some(
      (s) =>
        s.id !== existing.id &&
        s.active &&
        s.deleted_at === null &&
        s.name.toLowerCase() === trimmed.toLowerCase(),
    )
  ) {
    throw new Error("Já existe um aluno ativo cadastrado com esse nome.");
  }
  existing.name = trimmed;
  existing.birth_year = birthYear;
  existing.updated_at = new Date().toISOString();
  return { ...existing };
}

export function mockArchiveStudent(id: string): void {
  const existing = requireActiveStudent(id);
  const now = new Date().toISOString();
  existing.active = false;
  existing.deleted_at = now;
  existing.updated_at = now;
  if (currentStudentId === id) {
    currentStudentId = null;
  }
}

export function mockGetCurrentStudent(): Student | null {
  if (!currentStudentId) return null;
  const found = students.find(
    (s) => s.id === currentStudentId && s.active && s.deleted_at === null,
  );
  if (!found) {
    currentStudentId = null;
    return null;
  }
  return { ...found };
}

export function mockSetCurrentStudent(studentId: string): Student {
  const found = requireActiveStudent(studentId);
  currentStudentId = found.id;
  return { ...found };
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

function latestBlockFor(
  studentId: string,
  track: Track,
): BlockResultRecord | null {
  for (let i = blocksHistory.length - 1; i >= 0; i--) {
    const b = blocksHistory[i];
    if (b.student_id === studentId && b.track === track && !b.deleted_at) {
      return b;
    }
  }
  return null;
}

export function mockGetProgress(studentId: string): StudentProgressOverview {
  requireActiveStudent(studentId);

  const tracks: TrackProgressSummary[] = ALL_TRACKS.map((track) => {
    const state = getOrInitialState(studentId, track);
    const lastBlock = latestBlockFor(studentId, track);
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

export function mockStartBlock(
  studentId: string,
  track: Track,
  tzOffsetMinutes: number,
): StartedBlock {
  validateTzOffset(tzOffsetMinutes);
  requireActiveStudent(studentId);

  const initialState = getOrInitialState(studentId, track);
  const stageNum = parseStageNumber(initialState.current_stage);
  const internalQuestions = generateMockQuestions(track, stageNum, 20);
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
    tzOffsetMinutes,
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
  blocksHistory.push({
    id: nextMockUuid(),
    student_id: pending.studentId,
    track: pending.initialState.track,
    stage_id: pending.initialState.current_stage,
    origin: "screen",
    session_id: nextMockUuid(),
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

export function mockStartPlacement(
  studentId: string,
  track: Track,
): PlacementStep {
  requireActiveStudent(studentId);
  const placementId = nextMockUuid();
  const stageQuestions = generateMockQuestions(track, 1, 15);
  const pending: MockPendingPlacement = {
    placementId,
    studentId,
    track,
    currentStageNum: 1,
    lastMasteredNum: null,
    correctStreak: 0,
    errorStreak: 0,
    stageQuestionsCount: 0,
    questionsAsked: 0,
    stageQuestions,
    stageIndex: 0,
    questionNumber: 1,
  };
  pendingPlacements.set(placementId, pending);

  return {
    status: "in_progress",
    placement_id: placementId,
    question: {
      prompt: stageQuestions[0].prompt,
      answer_kind: stageQuestions[0].answerKind,
    },
    question_number: 1,
  };
}

export function mockPlacementAnswer(
  placementId: string,
  givenAnswer: string,
): PlacementStep {
  const pending = pendingPlacements.get(placementId);
  if (!pending) {
    throw new Error("Nivelamento desconhecido, já finalizado ou descartado.");
  }

  const currentQuestion = pending.stageQuestions[pending.stageIndex];
  const isCorrect = currentQuestion.check(givenAnswer);
  pending.questionsAsked += 1;
  pending.stageQuestionsCount += 1;

  let finished = false;
  const prevStage = pending.currentStageNum;

  if (isCorrect) {
    pending.errorStreak = 0;
    pending.correctStreak += 1;
    if (pending.correctStreak >= 5) {
      pending.lastMasteredNum = pending.currentStageNum;
      pending.correctStreak = 0;
      pending.errorStreak = 0;
      pending.stageQuestionsCount = 0;
      if (pending.currentStageNum >= TRACK_MAX_STAGE[pending.track]) {
        finished = true;
      } else {
        pending.currentStageNum += 1;
      }
    }
  } else {
    pending.correctStreak = 0;
    pending.errorStreak += 1;
    if (pending.errorStreak >= 2) {
      finished = true;
    }
  }

  if (!finished && pending.stageQuestionsCount >= 15) {
    finished = true;
  }

  if (finished) {
    pendingPlacements.delete(placementId);
    const placedNum =
      pending.lastMasteredNum !== null
        ? Math.max(1, pending.lastMasteredNum - 1)
        : 1;
    const placedStage = formatStageId(pending.track, placedNum);
    const lastMastered =
      pending.lastMasteredNum !== null
        ? formatStageId(pending.track, pending.lastMasteredNum)
        : null;

    progressMap.set(progressKey(pending.studentId, pending.track), {
      track: pending.track,
      current_stage: placedStage,
      consecutive_approvals: 0,
      time_goal_tightened: false,
      placed_by_placement: true,
    });

    return {
      status: "finished",
      result: {
        track: pending.track,
        placed_stage: placedStage,
        last_mastered: lastMastered,
        questions_asked: pending.questionsAsked,
      },
    };
  }

  if (pending.currentStageNum !== prevStage) {
    pending.stageQuestions = generateMockQuestions(
      pending.track,
      pending.currentStageNum,
      15,
    );
    pending.stageIndex = 0;
  } else {
    pending.stageIndex += 1;
  }
  pending.questionNumber += 1;

  const nextQ = pending.stageQuestions[pending.stageIndex];
  return {
    status: "in_progress",
    placement_id: pending.placementId,
    question: {
      prompt: nextQ.prompt,
      answer_kind: nextQ.answerKind,
    },
    question_number: pending.questionNumber,
  };
}

export function mockAbortPlacement(placementId: string): void {
  if (!pendingPlacements.delete(placementId)) {
    throw new Error("Nivelamento desconhecido ou já finalizado.");
  }
}

export function mockSetDailyBlockCount(count: 2 | 3): number {
  if (count !== 2 && count !== 3) {
    throw new Error("A quantidade diária de blocos deve ser 2 ou 3.");
  }
  dailyBlockCount = count;
  return dailyBlockCount;
}

export function mockGetDailyPlan(
  studentId: string,
  tzOffsetMinutes: number,
): DailyPlan {
  requireActiveStudent(studentId);
  validateTzOffset(tzOffsetMinutes);

  const nowUnix = Math.floor(Date.now() / 1000);
  const localDay = localDayFromUnix(nowUnix, tzOffsetMinutes);

  const studentBlocks = blocksHistory
    .filter((b) => b.student_id === studentId && !b.deleted_at)
    .slice()
    .reverse();

  let completedBlocks = 0;
  const daysSet = new Set<number>();
  let lastTrackToday: Track | null = null;
  const latestByTrack = new Map<Track, BlockResultRecord>();

  for (const b of studentBlocks) {
    const bDay = localDayFromIso(b.created_at, tzOffsetMinutes);
    daysSet.add(bDay);
    if (bDay === localDay) {
      completedBlocks += 1;
      if (lastTrackToday === null) {
        lastTrackToday = b.track;
      }
    }
    if (!latestByTrack.has(b.track)) {
      latestByTrack.set(b.track, b);
    }
  }

  let streakDays = 0;
  let cursor = daysSet.has(localDay)
    ? localDay
    : daysSet.has(localDay - 1)
      ? localDay - 1
      : null;
  while (cursor !== null && daysSet.has(cursor)) {
    streakDays += 1;
    cursor -= 1;
  }

  const tracks: DailyPlanTrack[] = ALL_TRACKS.map((track) => {
    const prog = progressMap.get(progressKey(studentId, track));
    const hasProgress = Boolean(prog);
    const currentStage = prog ? prog.current_stage : formatStageId(track, 1);
    const lastBlock = latestByTrack.get(track) ?? null;
    const isLast = parseStageNumber(currentStage) === TRACK_MAX_STAGE[track];
    const trackCompleted =
      hasProgress &&
      isLast &&
      lastBlock !== null &&
      lastBlock.stage_id === currentStage &&
      lastBlock.outcome === "advance";
    return {
      track,
      current_stage: currentStage,
      has_progress: hasProgress,
      track_completed: trackCompleted,
    };
  });

  const eligible = tracks.filter((t) => t.has_progress && !t.track_completed);
  let nextTrack: Track | null = null;
  if (eligible.length > 0) {
    let candidates =
      eligible.length >= 2 && lastTrackToday !== null
        ? eligible.filter((t) => t.track !== lastTrackToday)
        : eligible;
    if (candidates.length === 0) candidates = eligible;

    candidates.sort((a, b) => {
      const idxDiff =
        parseStageNumber(a.current_stage) - parseStageNumber(b.current_stage);
      if (idxDiff !== 0) return idxDiff;
      const aLast = latestByTrack.get(a.track);
      const bLast = latestByTrack.get(b.track);
      if (!aLast && bLast) return -1;
      if (aLast && !bLast) return 1;
      if (aLast && bLast) {
        const tsDiff =
          Date.parse(aLast.created_at) - Date.parse(bLast.created_at);
        if (tsDiff !== 0) return tsDiff;
        const idCmp = aLast.id.localeCompare(bLast.id);
        if (idCmp !== 0) return idCmp;
      }
      return TRACK_FIXED_ORDER[a.track] - TRACK_FIXED_ORDER[b.track];
    });
    nextTrack = candidates[0].track;
  }

  return {
    local_day: localDay,
    planned_blocks: dailyBlockCount,
    completed_blocks: completedBlocks,
    session_completed: completedBlocks >= dailyBlockCount,
    next_track: nextTrack,
    streak_days: streakDays,
    practiced_today: completedBlocks > 0,
    tracks,
  };
}
