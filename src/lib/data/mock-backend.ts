import {
  derivePrintParts,
  stagePrintStyle,
  stageQuestionsPerPage,
} from "$lib/print";
import {
  ALL_TRACKS,
  TrackLockedError,
  type AnswerKey,
  type AnswerKind,
  type BlockResultRecord,
  type CreateStudentInput,
  type DailyPlan,
  type DailyPlanTrack,
  type GradeSubmission,
  type GradedWorksheetResult,
  type IncorrectReason,
  type LatestPlacementRef,
  type Outcome,
  type PaperPlan,
  type PaperPlanTrack,
  type PdfExportKind,
  type PdfExportResult,
  type PlacementItemStatus,
  type PlacementResult,
  type PlacementResultDetail,
  type PlacementResultItem,
  type PlacementStageSummary,
  type PlacementStep,
  type PrepareTodaySheetsResult,
  type Prerequisite,
  type PrintableWorksheet,
  type ProgressState,
  type QuestionLayout,
  type ReviewItem,
  type StartedBlock,
  type StartedQuestion,
  type Student,
  type StudentProgressOverview,
  type SubmittedAnswerInput,
  type SubmittedBlock,
  type Track,
  type TrackInfo,
  type TrackProgressSummary,
  type TrackStatusItem,
  type UpdateStudentInput,
  type WorksheetKind,
  type WorksheetReviewItem,
  type WorksheetStatus,
  type WorksheetSummary,
} from "./types";

const MOCK_TRACK_CATALOG: TrackInfo[] = [
  { track: "addition", stage_count: 9, prerequisites: [] },
  { track: "subtraction", stage_count: 9, prerequisites: [] },
  { track: "multiplication", stage_count: 7, prerequisites: [] },
  { track: "division", stage_count: 5, prerequisites: [] },
  {
    track: "factors",
    stage_count: 8,
    prerequisites: [
      { track: "multiplication", min_stage_index: 5 },
      { track: "division", min_stage_index: 2 },
    ],
  },
  {
    track: "fractions",
    stage_count: 16,
    prerequisites: [
      { track: "factors", min_stage_index: 6 },
      { track: "multiplication", min_stage_index: 5 },
      { track: "division", min_stage_index: 3 },
    ],
  },
  {
    track: "decimals",
    stage_count: 16,
    prerequisites: [
      { track: "addition", min_stage_index: 7 },
      { track: "subtraction", min_stage_index: 7 },
      { track: "multiplication", min_stage_index: 6 },
      { track: "division", min_stage_index: 3 },
    ],
  },
  {
    track: "percent",
    stage_count: 15,
    prerequisites: [
      { track: "decimals", min_stage_index: 3 },
      { track: "fractions", min_stage_index: 3 },
      { track: "multiplication", min_stage_index: 6 },
      { track: "division", min_stage_index: 3 },
    ],
  },
  {
    track: "powers",
    stage_count: 12,
    prerequisites: [
      { track: "multiplication", min_stage_index: 6 },
      { track: "division", min_stage_index: 3 },
    ],
  },
];

const TRACK_MAX_STAGE: Record<Track, number> = {
  addition: 9,
  subtraction: 9,
  multiplication: 7,
  division: 5,
  factors: 8,
  fractions: 16,
  decimals: 16,
  percent: 15,
  powers: 12,
};

const TRACK_FIXED_ORDER: Record<Track, number> = {
  addition: 0,
  subtraction: 1,
  multiplication: 2,
  division: 3,
  factors: 4,
  fractions: 5,
  decimals: 6,
  percent: 7,
  powers: 8,
};

type MockVerdict =
  { kind: "correct" } | { kind: "incorrect"; reason: IncorrectReason };

interface MockQuestionInternal {
  position: number;
  prompt: string;
  answerKind: AnswerKind;
  layout: QuestionLayout;
  expectedDisplay: string;
  check: (given: string) => boolean;
  checkDetailed?: (given: string) => MockVerdict;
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

interface MockWorksheetRecord {
  id: string;
  shortCode: string;
  studentId: string;
  track: Track;
  stageId: string | null;
  kind: WorksheetKind;
  questionCount: number;
  seed: string;
  targetSeconds: number | null;
  items: Array<MockQuestionInternal & { stageId: string }>;
  status: WorksheetStatus;
  printedCount: number;
  createdAt: string;
  gradedAt: string | null;
  totalSeconds: number | null;
}

interface MockStoredPlacementGrading {
  mode: string;
  graded_at: string;
  total_seconds?: number;
  items: Array<{
    position: number;
    status: PlacementItemStatus;
    given_answer?: string;
  }>;
}

const students: Student[] = [];
const progressMap = new Map<string, ProgressState>();
const blocksHistory: BlockResultRecord[] = [];
const pendingBlocks = new Map<string, MockPendingBlock>();
const pendingPlacements = new Map<string, MockPendingPlacement>();
const worksheets: MockWorksheetRecord[] = [];
const placementGradings = new Map<string, MockStoredPlacementGrading>();
const manualTrackUnlocks = new Set<string>();
const seenStageIntros = new Set<string>();
const sheetsPerDayOverrides = new Map<string, number>();
let mockPdfExportFolder: string | null = null;
let nextWorksheetShortNumber = 1;
let currentStudentId: string | null = null;
let dailyBlockCount = 3;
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
  worksheets.length = 0;
  placementGradings.clear();
  manualTrackUnlocks.clear();
  seenStageIntros.clear();
  sheetsPerDayOverrides.clear();
  mockPdfExportFolder = null;
  nextWorksheetShortNumber = 1;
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
  } else if (track === "factors" && (num === 4 || num === 6)) {
    initial = 20;
  } else if (track === "factors" && (num === 7 || num === 8)) {
    initial = 35;
  } else if (track === "fractions" && num >= 2 && num <= 9) {
    initial = 20;
  } else if (track === "fractions" && num >= 10) {
    initial = 35;
  } else if (
    track === "decimals" &&
    ((num >= 3 && num <= 7) || (num >= 10 && num <= 12))
  ) {
    initial = 20;
  } else if (track === "decimals" && (num === 8 || num === 9 || num >= 13)) {
    initial = 35;
  } else if (
    track === "percent" &&
    (num === 3 || num === 4 || (num >= 6 && num <= 8))
  ) {
    initial = 20;
  } else if (track === "percent" && num >= 9) {
    initial = 35;
  } else if (track === "powers" && (num === 6 || num === 9)) {
    initial = 20;
  } else if (track === "powers" && num >= 10) {
    initial = 35;
  }
  return tightened ? Math.floor((initial * 8 + 5) / 10) : initial;
}

function parseMockDecimal(
  raw: string,
): { units: number; scale: number } | null {
  const trimmed = raw.trim();
  if (!trimmed || !/^[0-9,.]+$/.test(trimmed)) return null;
  const seps = trimmed.match(/[,.]/g);
  if (seps && seps.length > 1) return null;
  let intPart = trimmed;
  let fracPart = "";
  if (seps && seps.length === 1) {
    const idx = trimmed.search(/[,.]/);
    intPart = trimmed.slice(0, idx);
    fracPart = trimmed.slice(idx + 1);
    if (!fracPart) return null;
  }
  const totalDigits = intPart.length + fracPart.length;
  if (totalDigits === 0 || totalDigits > 9) return null;
  let units = Number.parseInt(intPart + fracPart, 10);
  let scale = fracPart.length;
  while (scale > 0 && units % 10 === 0) {
    units = Math.floor(units / 10);
    scale -= 1;
  }
  return { units, scale };
}

function checkMockDecimal(
  expUnits: number,
  expScale: number,
  given: string,
): boolean {
  const parsed = parseMockDecimal(given);
  if (!parsed) return false;
  let u = expUnits;
  let s = expScale;
  while (s > 0 && u % 10 === 0) {
    u = Math.floor(u / 10);
    s -= 1;
  }
  return parsed.units === u && parsed.scale === s;
}

function parseMockRational(
  raw: string,
):
  | { kind: "int"; value: number }
  | { kind: "frac"; num: number; den: number }
  | { kind: "mixed"; whole: number; num: number; den: number }
  | null {
  const trimmed = raw.trim();
  if (!trimmed || !/^[\d/\s]+$/.test(trimmed)) return null;
  const slashes = trimmed.match(/\//g);
  if (slashes && slashes.length > 1) return null;
  const normalized = trimmed.replace(/\s*\/\s*/, "/");
  const tokens = normalized.split(/\s+/).filter(Boolean);
  const parsePart = (s: string): number | null => {
    if (!/^\d{1,6}$/.test(s)) return null;
    return Number.parseInt(s, 10);
  };
  if (tokens.length === 1) {
    if (tokens[0].includes("/")) {
      const [a, b] = tokens[0].split("/");
      const num = parsePart(a);
      const den = parsePart(b);
      if (num === null || den === null || den === 0) return null;
      return { kind: "frac", num, den };
    }
    const v = parsePart(tokens[0]);
    return v === null ? null : { kind: "int", value: v };
  }
  if (
    tokens.length === 2 &&
    !tokens[0].includes("/") &&
    tokens[1].includes("/")
  ) {
    const whole = parsePart(tokens[0]);
    const [a, b] = tokens[1].split("/");
    const num = parsePart(a);
    const den = parsePart(b);
    if (whole === null || num === null || den === null || den === 0)
      return null;
    return { kind: "mixed", whole, num, den };
  }
  return null;
}

function evaluateMockRational(
  expected:
    | { kind: "int"; value: number }
    | { kind: "frac"; num: number; den: number }
    | { kind: "mixed"; whole: number; num: number; den: number },
  raw: string,
): MockVerdict {
  const parsed = parseMockRational(raw);
  if (!parsed) return { kind: "incorrect", reason: "wrong" };

  if (expected.kind === "int") {
    if (parsed.kind === "int") {
      return parsed.value === expected.value
        ? { kind: "correct" }
        : { kind: "incorrect", reason: "wrong" };
    }
    const num =
      parsed.kind === "frac"
        ? parsed.num
        : parsed.whole * parsed.den + parsed.num;
    return num === expected.value * parsed.den
      ? { kind: "incorrect", reason: "not_simplified" }
      : { kind: "incorrect", reason: "wrong" };
  }

  if (expected.kind === "frac") {
    if (parsed.kind === "int") return { kind: "incorrect", reason: "wrong" };
    if (parsed.kind === "frac") {
      if (parsed.num * expected.den !== expected.num * parsed.den) {
        return { kind: "incorrect", reason: "wrong" };
      }
      return parsed.num === expected.num && parsed.den === expected.den
        ? { kind: "correct" }
        : { kind: "incorrect", reason: "not_simplified" };
    }
    const tot = parsed.whole * parsed.den + parsed.num;
    if (tot * expected.den !== expected.num * parsed.den) {
      return { kind: "incorrect", reason: "wrong" };
    }
    return mockGcd(parsed.num, parsed.den) > 1
      ? { kind: "incorrect", reason: "not_simplified" }
      : { kind: "incorrect", reason: "wrong_format" };
  }

  const expTot = expected.whole * expected.den + expected.num;
  if (parsed.kind === "int") return { kind: "incorrect", reason: "wrong" };
  if (parsed.kind === "frac") {
    if (parsed.num * expected.den !== expTot * parsed.den) {
      return { kind: "incorrect", reason: "wrong" };
    }
    return mockGcd(parsed.num, parsed.den) > 1
      ? { kind: "incorrect", reason: "not_simplified" }
      : { kind: "incorrect", reason: "wrong_format" };
  }
  const tot = parsed.whole * parsed.den + parsed.num;
  if (tot * expected.den !== expTot * parsed.den) {
    return { kind: "incorrect", reason: "wrong" };
  }
  if (
    parsed.whole === expected.whole &&
    parsed.num === expected.num &&
    parsed.den === expected.den
  ) {
    return { kind: "correct" };
  }
  return mockGcd(parsed.num, parsed.den) > 1
    ? { kind: "incorrect", reason: "not_simplified" }
    : { kind: "incorrect", reason: "wrong_format" };
}

export function mockSetStudentStageForDev(
  studentId: string,
  track: Track,
  stageId: string,
): void {
  progressMap.set(progressKey(studentId, track), {
    track,
    current_stage: stageId,
    consecutive_approvals: 0,
    time_goal_tightened: false,
    placed_by_placement: false,
  });
}

export interface DevCustomWorksheetInput {
  studentId: string;
  track: Track;
  stageId: string | null;
  kind: WorksheetKind;
  targetMinutes?: number | null;
  questions: Array<{
    position: number;
    stageId: string;
    prompt: string;
    answerKind: AnswerKind;
    layout: QuestionLayout;
    expectedDisplay?: string;
  }>;
}

export function mockRegisterCustomWorksheetForDev(
  input: DevCustomWorksheetInput,
): WorksheetSummary {
  requireActiveStudent(input.studentId);
  const now = new Date().toISOString();
  const items = input.questions.map((q) => {
    const expected = q.expectedDisplay ?? "0";
    return {
      position: q.position,
      stageId: q.stageId,
      prompt: q.prompt,
      answerKind: q.answerKind,
      layout: q.layout,
      expectedDisplay: expected,
      check: (given: string) => given.trim() === expected.trim(),
    };
  });
  const rec: MockWorksheetRecord = {
    id: nextMockUuid(),
    shortCode: formatShortCode(nextWorksheetShortNumber++),
    studentId: input.studentId,
    track: input.track,
    stageId: input.stageId,
    kind: input.kind,
    questionCount: items.length,
    seed: String(nextIdCounter),
    targetSeconds:
      input.kind === "practice" && input.targetMinutes != null
        ? input.targetMinutes * 60
        : null,
    items,
    status: "pending",
    printedCount: 0,
    createdAt: now,
    gradedAt: null,
    totalSeconds: null,
  };
  worksheets.push(rec);
  return toWorksheetSummary(rec);
}

if (typeof window !== "undefined" && import.meta.env.DEV) {
  (
    window as unknown as {
      __DEGRAU_MOCK_BACKEND__?: {
        setTrackStage: (
          studentId: string,
          track: Track,
          stageId: string,
        ) => void;
        registerWorksheet: (input: DevCustomWorksheetInput) => WorksheetSummary;
      };
    }
  ).__DEGRAU_MOCK_BACKEND__ = {
    setTrackStage: mockSetStudentStageForDev,
    registerWorksheet: mockRegisterCustomWorksheetForDev,
  };
}

function mockGcd(a: number, b: number): number {
  let x = Math.abs(a);
  let y = Math.abs(b);
  while (y !== 0) {
    const r = x % y;
    x = y;
    y = r;
  }
  return x;
}

function mockLcm(a: number, b: number): number {
  return Math.floor(a / mockGcd(a, b)) * b;
}

export function mockListTrackCatalog(): TrackInfo[] {
  return MOCK_TRACK_CATALOG.map((info) => ({
    ...info,
    prerequisites: info.prerequisites.map((p) => ({ ...p })),
    stages: Array.from({ length: info.stage_count }, (_, idx) => {
      const stageId = `${info.track}.${String(idx + 1).padStart(2, "0")}`;
      return {
        stage_id: stageId,
        print_style: stagePrintStyle(stageId),
        questions_per_page: stageQuestionsPerPage(stageId),
      };
    }),
  }));
}

export function mockGetTrackStatus(studentId: string): TrackStatusItem[] {
  return MOCK_TRACK_CATALOG.map((info) => {
    const missing: Prerequisite[] = [];
    for (const req of info.prerequisites) {
      const prog = progressMap.get(progressKey(studentId, req.track));
      const stageNum = prog ? parseStageNumber(prog.current_stage) : 0;
      if (!prog || stageNum < req.min_stage_index) {
        missing.push({ ...req });
      }
    }
    if (missing.length === 0) {
      return {
        track: info.track,
        unlocked: true,
        reason: "prerequisite_met",
        missing: [],
      };
    }
    if (progressMap.has(progressKey(studentId, info.track))) {
      return {
        track: info.track,
        unlocked: true,
        reason: "has_progress",
        missing: [],
      };
    }
    if (manualTrackUnlocks.has(`${studentId}:${info.track}`)) {
      return {
        track: info.track,
        unlocked: true,
        reason: "parent_unlocked",
        missing: [],
      };
    }
    return {
      track: info.track,
      unlocked: false,
      reason: "locked",
      missing,
    };
  });
}

function requireMockTrackUnlocked(studentId: string, track: Track): void {
  const status = mockGetTrackStatus(studentId).find((s) => s.track === track);
  if (!status?.unlocked) {
    throw new TrackLockedError(track);
  }
}

export function mockSetTrackUnlocked(
  studentId: string,
  track: Track,
  unlocked: boolean,
): TrackStatusItem {
  const key = `${studentId}:${track}`;
  if (unlocked) {
    manualTrackUnlocks.add(key);
  } else {
    manualTrackUnlocks.delete(key);
  }
  const found = mockGetTrackStatus(studentId).find((s) => s.track === track);
  if (!found) {
    throw new Error(`Trilha desconhecida: ${track}`);
  }
  return found;
}

export function mockMarkStageIntroSeen(
  studentId: string,
  stageId: string,
): void {
  requireActiveStudent(studentId);
  seenStageIntros.add(`${studentId}:${stageId}`);
}

export function mockIsStageIntroSeen(
  studentId: string,
  stageId: string,
): boolean {
  return seenStageIntros.has(`${studentId}:${stageId}`);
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
        layout: "equation",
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
        layout: "equation",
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
        layout: "equation",
        expectedDisplay: String(ans),
        check: (g) => checkIntAnswer(ans, g),
      });
    } else if (track === "factors") {
      if (stageNum === 1) {
        const s = 2 + (i % 8);
        const k = 1 + (Math.floor(i / 8) % 4);
        const ans = (k + 3) * s;
        out.push({
          position: pos,
          prompt: `${k * s}, ${(k + 1) * s}, ${(k + 2) * s}, __`,
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: String(ans),
          check: (g) => checkIntAnswer(ans, g),
        });
      } else if (stageNum === 2) {
        const s = 2 + (i % 11);
        const k = 1 + (Math.floor(i / 11) % 4);
        const terms = [k * s, (k + 1) * s, (k + 2) * s, (k + 3) * s];
        const hiddenPos = i % 4;
        const ans = terms[hiddenPos];
        const prompt = terms
          .map((t, idx) => (idx === hiddenPos ? "__" : String(t)))
          .join(", ");
        out.push({
          position: pos,
          prompt,
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: String(ans),
          check: (g) => checkIntAnswer(ans, g),
        });
      } else if (stageNum === 3 || stageNum === 4 || stageNum === 7) {
        const a = stageNum === 7 ? 12 : 2 + (i % 5);
        const b =
          stageNum === 7 ? 18 : stageNum === 3 ? a * (2 + (i % 3)) : a + 3;
        const ans = mockLcm(a, b);
        out.push({
          position: pos,
          prompt: `MMC(${a}, ${b})`,
          answerKind: "integer",
          layout: "equation",
          expectedDisplay: String(ans),
          check: (g) => checkIntAnswer(ans, g),
        });
      } else {
        const a = stageNum === 8 ? 48 : 12;
        const b = stageNum === 8 ? 36 : stageNum === 5 ? 4 : 18;
        const ans = mockGcd(a, b);
        out.push({
          position: pos,
          prompt: `MDC(${a}, ${b})`,
          answerKind: "integer",
          layout: "equation",
          expectedDisplay: String(ans),
          check: (g) => checkIntAnswer(ans, g),
        });
      }
    } else if (track === "fractions") {
      if (stageNum === 1 || stageNum === 2) {
        const k = 2 + (i % 4);
        const hideDen = stageNum === 2 && i % 2 === 1;
        const ans = hideDen ? 3 * k : 1 * k;
        const prompt = hideDen ? `1/3 = ${k}/__` : `1/2 = __/${2 * k}`;
        const expVal = hideDen ? ans : k;
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "int", value: expVal }, g);
        out.push({
          position: pos,
          prompt,
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: String(expVal),
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 3 || stageNum === 4) {
        const gMul = stageNum === 3 ? 2 + (i % 2) : 2 + (i % 5);
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "frac", num: 1, den: 2 }, g);
        out.push({
          position: pos,
          prompt: `${gMul}/${2 * gMul}`,
          answerKind: "fraction",
          layout: "equation",
          expectedDisplay: "1/2",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 5) {
        const a = i === 0 ? 1 : 1 + (i % 2);
        const b = i === 0 ? 1 : 1 + ((i + 1) % 3);
        const d = 7;
        const sum = a + b;
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "frac", num: sum, den: d }, g);
        out.push({
          position: pos,
          prompt: `${a}/${d} + ${b}/${d}`,
          answerKind: "fraction",
          layout: "equation",
          expectedDisplay: `${sum}/${d}`,
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 6) {
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "frac", num: 3, den: 7 }, g);
        out.push({
          position: pos,
          prompt: `5/7 \u2212 2/7`,
          answerKind: "fraction",
          layout: "equation",
          expectedDisplay: "3/7",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 7) {
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "frac", num: 2, den: 3 }, g);
        out.push({
          position: pos,
          prompt: `1/6 + 3/6`,
          answerKind: "fraction",
          layout: "equation",
          expectedDisplay: "2/3",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 8) {
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "mixed", whole: 1, num: 3, den: 4 }, g);
        out.push({
          position: pos,
          prompt: "7/4",
          answerKind: "mixed",
          layout: "equation",
          expectedDisplay: "1 3/4",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 9) {
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "int", value: 7 }, g);
        out.push({
          position: pos,
          prompt: "2 1/3 = __/3",
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: "7",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 10) {
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "mixed", whole: 1, num: 1, den: 2 }, g);
        out.push({
          position: pos,
          prompt: "3/4 + 3/4",
          answerKind: "mixed",
          layout: "equation",
          expectedDisplay: "1 1/2",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 16) {
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "int", value: 2 }, g);
        out.push({
          position: pos,
          prompt: `3/4 \u00F7 3/8`,
          answerKind: "integer",
          layout: "equation",
          expectedDisplay: "2",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else {
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "frac", num: 3, den: 4 }, g);
        out.push({
          position: pos,
          prompt: "1/2 + 1/4",
          answerKind: "fraction",
          layout: "equation",
          expectedDisplay: "3/4",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      }
    } else if (track === "decimals") {
      if (stageNum === 1) {
        const w = i % 4;
        const u = 1 + (i % 9);
        const ans = w * 10 + u;
        out.push({
          position: pos,
          prompt: `${w},${u} = __/10`,
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: String(ans),
          check: (g) => checkMockDecimal(ans, 0, g),
        });
      } else if (stageNum === 2) {
        const w = i % 3;
        const c = 7 + (i % 8) * 11;
        const ans = w * 100 + c;
        out.push({
          position: pos,
          prompt: `${w},${String(c).padStart(2, "0")} = __/100`,
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: String(ans),
          check: (g) => checkMockDecimal(ans, 0, g),
        });
      } else if (stageNum === 5) {
        // Questões 1 e 2 fixas em "0,8 + 0,5" = "1,3" para validação E2E de "1,3" e "1.3"
        const a = i < 2 ? 8 : 2 + (i % 7);
        const b = i < 2 ? 5 : 1 + ((i + 2) % 8);
        const sum = a + b;
        const isInt = sum % 10 === 0;
        const disp = isInt
          ? String(Math.floor(sum / 10))
          : `${Math.floor(sum / 10)},${sum % 10}`;
        out.push({
          position: pos,
          prompt: `0,${a} + 0,${b}`,
          answerKind: isInt ? "integer" : "decimal",
          layout: "equation",
          expectedDisplay: disp,
          check: (g) => checkMockDecimal(sum, 1, g),
        });
      } else {
        out.push({
          position: pos,
          prompt: "1,25 + 0,5",
          answerKind: "decimal",
          layout: "equation",
          expectedDisplay: "1,75",
          check: (g) => checkMockDecimal(175, 2, g),
        });
      }
    } else if (track === "percent") {
      if (stageNum === 1) {
        // Questão 1 fixa em "35%" = "0,35" para validação E2E de "0,35"
        const p = i === 0 ? 35 : 5 + ((i * 7) % 90);
        const isOneDec = p % 10 === 0;
        const disp = isOneDec
          ? `0,${Math.floor(p / 10)}`
          : `0,${String(p).padStart(2, "0")}`;
        out.push({
          position: pos,
          prompt: `${p}%`,
          answerKind: "decimal",
          layout: "equation",
          expectedDisplay: disp,
          check: (g) => checkMockDecimal(p, 2, g),
        });
      } else if (stageNum === 2) {
        const p = i === 0 ? 35 : 5 + ((i * 7) % 90);
        const disp =
          p % 10 === 0
            ? `0,${Math.floor(p / 10)}`
            : `0,${String(p).padStart(2, "0")}`;
        out.push({
          position: pos,
          prompt: `${disp} = __%`,
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: String(p),
          check: (g) => g.trim() === String(p),
        });
      } else if (stageNum === 3) {
        const detailed = (g: string) =>
          evaluateMockRational({ kind: "frac", num: 1, den: 4 }, g);
        out.push({
          position: pos,
          prompt: "25%",
          answerKind: "fraction",
          layout: "equation",
          expectedDisplay: "1/4",
          check: (g) => detailed(g).kind === "correct",
          checkDetailed: detailed,
        });
      } else if (stageNum === 4) {
        // Questão 1 fixa em "1/4 = __%" = "25" para validação E2E de fração empilhada + lacuna "__%"
        const samples: Array<[number, number, number]> = [
          [1, 4, 25],
          [1, 2, 50],
          [3, 4, 75],
          [1, 5, 20],
          [3, 5, 60],
          [7, 10, 70],
          [9, 20, 45],
          [3, 25, 12],
        ];
        const [num, den, pct] = samples[i % samples.length];
        out.push({
          position: pos,
          prompt: `${num}/${den} = __%`,
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: String(pct),
          check: (g) => g.trim() === String(pct),
        });
      } else if (stageNum === 15) {
        out.push({
          position: pos,
          prompt: "25% \u00D7 __ = 20",
          answerKind: "integer",
          layout: "blank",
          expectedDisplay: "80",
          check: (g) => g.trim() === "80",
        });
      } else {
        out.push({
          position: pos,
          prompt: "25% \u00D7 80",
          answerKind: "integer",
          layout: "equation",
          expectedDisplay: "20",
          check: (g) => g.trim() === "20",
        });
      }
    } else if (track === "powers") {
      if (stageNum === 1) {
        // Questão 1 fixa em "6^2" = "36" para validação E2E de expoente sobrescrito
        const base = i === 0 ? 6 : 2 + (i % 9);
        const ans = base * base;
        out.push({
          position: pos,
          prompt: `${base}^2`,
          answerKind: "integer",
          layout: "equation",
          expectedDisplay: String(ans),
          check: (g) => g.trim() === String(ans),
        });
      } else if (stageNum === 8) {
        const root = 2 + (i % 9);
        out.push({
          position: pos,
          prompt: `\u221A${root * root}`,
          answerKind: "integer",
          layout: "equation",
          expectedDisplay: String(root),
          check: (g) => g.trim() === String(root),
        });
      } else if (stageNum === 12) {
        // Questão 1 fixa em "√(3^2 + 4^2)" = "5" para validação E2E de raiz + expoentes
        const triples: Array<[number, number, number]> = [
          [3, 4, 5],
          [6, 8, 10],
          [5, 12, 13],
          [8, 15, 17],
          [9, 12, 15],
        ];
        const [a, b, c] = triples[i % triples.length];
        out.push({
          position: pos,
          prompt: `\u221A(${a}^2 + ${b}^2)`,
          answerKind: "integer",
          layout: "equation",
          expectedDisplay: String(c),
          check: (g) => g.trim() === String(c),
        });
      } else {
        out.push({
          position: pos,
          prompt: "2^5",
          answerKind: "integer",
          layout: "equation",
          expectedDisplay: "32",
          check: (g) => g.trim() === "32",
        });
      }
    } else if (stageNum === 3 || stageNum === 5) {
      const divisor = stageNum === 3 ? 2 + (i % 7) : 11 + (i % 9);
      const quotient = 2 + (i % 5);
      const remainder = 1 + (i % (divisor - 1));
      const dividend = divisor * quotient + remainder;
      out.push({
        position: pos,
        prompt: `${dividend} \u00F7 ${divisor}`,
        answerKind: "quotient_remainder",
        layout: "equation",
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
        layout: "equation",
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

export function mockLatestPlacementByTrack(
  studentId: string,
): Map<Track, LatestPlacementRef> {
  const byTrack = new Map<Track, LatestPlacementRef>();
  for (const ws of worksheets) {
    if (
      ws.studentId !== studentId ||
      ws.kind !== "placement" ||
      ws.status !== "graded" ||
      !ws.gradedAt
    ) {
      continue;
    }
    const existing = byTrack.get(ws.track);
    if (!existing || ws.gradedAt >= existing.graded_at) {
      byTrack.set(ws.track, {
        worksheet_id: ws.id,
        short_code: ws.shortCode,
        graded_at: ws.gradedAt,
        details_available: placementGradings.has(ws.id),
      });
    }
  }
  return byTrack;
}

export function mockGetProgress(studentId: string): StudentProgressOverview {
  requireActiveStudent(studentId);
  const statusMap = new Map(
    mockGetTrackStatus(studentId).map((s) => [s.track, s.unlocked]),
  );
  const latestPlacements = mockLatestPlacementByTrack(studentId);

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
      unlocked: statusMap.get(track) ?? false,
      stage_intro_seen: mockIsStageIntroSeen(studentId, state.current_stage),
      last_block: lastBlock,
      latest_placement: latestPlacements.get(track) ?? null,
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
  requireMockTrackUnlocked(studentId, track);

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
      layout: q.layout,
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
    stage_intro_seen: mockIsStageIntroSeen(
      studentId,
      initialState.current_stage,
    ),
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

    const verdict: MockVerdict = q.checkDetailed
      ? q.checkDetailed(given)
      : q.check(given)
        ? { kind: "correct" }
        : { kind: "incorrect", reason: "wrong" };

    if (verdict.kind === "correct") {
      correctCount += 1;
    } else {
      review.push({
        position: q.position,
        prompt: q.prompt,
        expected_display: q.expectedDisplay,
        given_answer: given.trim(),
        reason: verdict.reason,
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
    engine_version: 3,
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
  requireMockTrackUnlocked(studentId, track);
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
      layout: stageQuestions[0].layout,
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
      layout: nextQ.layout,
    },
    question_number: pending.questionNumber,
  };
}

export function mockAbortPlacement(placementId: string): void {
  if (!pendingPlacements.delete(placementId)) {
    throw new Error("Nivelamento desconhecido ou já finalizado.");
  }
}

export function mockSetDailyBlockCount(count: number): number {
  if (!Number.isInteger(count) || count < 1 || count > 6) {
    throw new Error("A quantidade diária de blocos deve estar entre 1 e 6.");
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

  const statusMap = new Map(
    mockGetTrackStatus(studentId).map((s) => [s.track, s.unlocked]),
  );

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
      unlocked: statusMap.get(track) ?? false,
    };
  });

  const eligible = tracks.filter(
    (t) => t.unlocked && t.has_progress && !t.track_completed,
  );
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

function toWorksheetSummary(w: MockWorksheetRecord): WorksheetSummary {
  return {
    worksheet_id: w.id,
    short_code: w.shortCode,
    kind: w.kind,
    student_id: w.studentId,
    track: w.track,
    stage_id: w.stageId,
    question_count: w.questionCount,
    status: w.status,
    printed_count: w.printedCount,
    created_at: w.createdAt,
    graded_at: w.gradedAt,
  };
}

function formatShortCode(num: number): string {
  return `F-${String(num).padStart(4, "0")}`;
}

export function mockCreateWorksheets(
  studentId: string,
  track: Track,
  stageId: string | null,
  count: number,
): WorksheetSummary[] {
  if (!Number.isInteger(count) || count < 1 || count > 5) {
    throw new Error("A quantidade de folhas deve estar entre 1 e 5.");
  }
  requireActiveStudent(studentId);
  requireMockTrackUnlocked(studentId, track);
  const resolvedStage =
    stageId ?? getOrInitialState(studentId, track).current_stage;
  const stageNum = parseStageNumber(resolvedStage);
  if (stageNum < 1 || stageNum > TRACK_MAX_STAGE[track]) {
    throw new Error(`Etapa inválida: ${resolvedStage}`);
  }

  const now = new Date().toISOString();
  const currentState = getOrInitialState(studentId, track);
  const goalPerQ = goalSecondsFor(
    track,
    stageNum,
    currentState.time_goal_tightened,
  );
  const targetSeconds = goalPerQ * 20;
  const created: WorksheetSummary[] = [];

  for (let i = 0; i < count; i++) {
    const seedNum = nextIdCounter + i + 1;
    const raw = generateMockQuestions(track, stageNum, 20).map((q) => ({
      ...q,
      stageId: resolvedStage,
    }));
    const rec: MockWorksheetRecord = {
      id: nextMockUuid(),
      shortCode: formatShortCode(nextWorksheetShortNumber++),
      studentId,
      track,
      stageId: resolvedStage,
      kind: "practice",
      questionCount: 20,
      seed: String(seedNum),
      targetSeconds,
      items: raw,
      status: "pending",
      printedCount: 0,
      createdAt: now,
      gradedAt: null,
      totalSeconds: null,
    };
    worksheets.push(rec);
    created.push(toWorksheetSummary(rec));
  }
  return created;
}

export function mockCreatePlacementWorksheet(
  studentId: string,
  track: Track,
): WorksheetSummary {
  requireActiveStudent(studentId);
  requireMockTrackUnlocked(studentId, track);
  const maxStage = TRACK_MAX_STAGE[track];
  const items: Array<MockQuestionInternal & { stageId: string }> = [];
  const seenPrompts = new Set<string>();
  let pos = 1;
  for (let s = 1; s <= maxStage; s++) {
    const stg = formatStageId(track, s);
    const candidates = generateMockQuestions(track, s, 20);
    const chosen: MockQuestionInternal[] = [];
    for (const q of candidates) {
      if (chosen.length >= 4) break;
      if (!seenPrompts.has(q.prompt)) {
        seenPrompts.add(q.prompt);
        chosen.push(q);
      }
    }
    for (const q of candidates) {
      if (chosen.length >= 4) break;
      if (!chosen.includes(q)) {
        chosen.push(q);
      }
    }
    for (const q of chosen) {
      items.push({ ...q, position: pos++, stageId: stg });
    }
  }
  const now = new Date().toISOString();
  const rec: MockWorksheetRecord = {
    id: nextMockUuid(),
    shortCode: formatShortCode(nextWorksheetShortNumber++),
    studentId,
    track,
    stageId: null,
    kind: "placement",
    questionCount: maxStage * 4,
    seed: String(nextIdCounter),
    targetSeconds: null,
    items,
    status: "pending",
    printedCount: 0,
    createdAt: now,
    gradedAt: null,
    totalSeconds: null,
  };
  worksheets.push(rec);
  return toWorksheetSummary(rec);
}

export function mockListWorksheets(
  studentId: string,
  status: WorksheetStatus | null = null,
): WorksheetSummary[] {
  requireActiveStudent(studentId);
  return worksheets
    .filter(
      (w) =>
        w.studentId === studentId && (status === null || w.status === status),
    )
    .slice()
    .reverse()
    .map(toWorksheetSummary);
}

export function mockGetWorksheetForPrint(
  worksheetId: string,
): PrintableWorksheet {
  const ws = worksheets.find((w) => w.id === worksheetId);
  if (!ws) throw new Error("Folha não encontrada.");
  const student = requireActiveStudent(ws.studentId);
  const printStyle =
    ws.kind === "practice" ? stagePrintStyle(ws.stageId) : "horizontal";
  const questionsPerPage =
    ws.kind === "practice" ? stageQuestionsPerPage(ws.stageId) : 20;
  return {
    worksheet_id: ws.id,
    short_code: ws.shortCode,
    kind: ws.kind,
    student_name: student.name,
    track: ws.track,
    stage_id: ws.stageId,
    created_at: ws.createdAt,
    question_count: ws.questionCount,
    ...(ws.kind === "practice" && ws.targetSeconds !== null
      ? { target_minutes: Math.ceil(ws.targetSeconds / 60) }
      : {}),
    print_style: printStyle,
    questions_per_page: questionsPerPage,
    questions: ws.items.map((item) => {
      const parts =
        stagePrintStyle(item.stageId) !== "horizontal"
          ? derivePrintParts(item.stageId, item.prompt)
          : null;
      return {
        position: item.position,
        prompt: item.prompt,
        answer_kind: item.answerKind,
        layout: item.layout,
        ...(parts ? { parts } : {}),
      };
    }),
  };
}

export function mockGetAnswerKey(worksheetId: string): AnswerKey {
  const ws = worksheets.find((w) => w.id === worksheetId);
  if (!ws) throw new Error("Folha não encontrada.");
  return {
    worksheet_id: ws.id,
    short_code: ws.shortCode,
    kind: ws.kind,
    stage_id: ws.stageId,
    items: ws.items.map((item) => ({
      position: item.position,
      stage_id: item.stageId,
      expected_display: item.expectedDisplay,
    })),
  };
}

export function mockMarkWorksheetPrinted(
  worksheetId: string,
): WorksheetSummary {
  const ws = worksheets.find((w) => w.id === worksheetId);
  if (!ws) throw new Error("Folha não encontrada.");
  ws.printedCount += 1;
  return toWorksheetSummary(ws);
}

export function mockGradeWorksheet(
  studentId: string,
  worksheetId: string,
  submission: GradeSubmission,
  totalSeconds: number,
  tzOffsetMinutes: number,
): GradedWorksheetResult {
  validateTzOffset(tzOffsetMinutes);
  if (totalSeconds < 1 || totalSeconds > 7200) {
    throw new Error("Tempo total da folha deve estar entre 1 e 7200 segundos.");
  }
  requireActiveStudent(studentId);
  const ws = worksheets.find((w) => w.id === worksheetId);
  if (!ws) throw new Error("Folha não encontrada.");
  if (ws.studentId !== studentId) {
    throw new Error("Esta folha pertence a outro aluno.");
  }
  if (ws.kind !== "practice" || !ws.stageId) {
    throw new Error("Folha inválida para correção de treino.");
  }
  if (ws.status !== "pending") {
    throw new Error("Esta folha já foi corrigida anteriormente.");
  }

  let correctCount = 0;
  const review: WorksheetReviewItem[] = [];

  if (submission.mode === "answers") {
    if (submission.answers.length !== 20) {
      throw new Error("A correção exige exatamente 20 respostas.");
    }
    const byPos = new Map(submission.answers.map((a) => [a.position, a]));
    for (const item of ws.items) {
      const raw = byPos.get(item.position)?.given_answer ?? "";
      const verdict: MockVerdict = item.checkDetailed
        ? item.checkDetailed(raw)
        : item.check(raw)
          ? { kind: "correct" }
          : { kind: "incorrect", reason: "wrong" };
      if (verdict.kind === "correct") {
        correctCount += 1;
      } else {
        review.push({
          position: item.position,
          prompt: item.prompt,
          expected_display: item.expectedDisplay,
          given_answer: raw.trim(),
          reason: verdict.reason,
        });
      }
    }
  } else {
    if (submission.marks.length !== 20) {
      throw new Error("A correção exige exatamente 20 marcações.");
    }
    const byPos = new Map(submission.marks.map((m) => [m.position, m]));
    for (const item of ws.items) {
      const ok = Boolean(byPos.get(item.position)?.correct);
      if (ok) {
        correctCount += 1;
      } else {
        review.push({
          position: item.position,
          prompt: item.prompt,
          expected_display: item.expectedDisplay,
          given_answer: null,
          reason: "wrong",
        });
      }
    }
  }

  const currentState = getOrInitialState(studentId, ws.track);
  const progressApplied = currentState.current_stage === ws.stageId;
  const stageNum = parseStageNumber(ws.stageId);
  const goalSeconds = goalSecondsFor(
    ws.track,
    stageNum,
    currentState.time_goal_tightened,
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

  const maxStage = TRACK_MAX_STAGE[ws.track];
  let nextStage = ws.stageId;
  let trackCompleted = false;
  let consecutiveApprovals = currentState.consecutive_approvals;
  let tightened = currentState.time_goal_tightened;

  if (outcome === "advance") {
    consecutiveApprovals += 1;
    tightened = tightened || consecutiveApprovals >= 3;
    if (stageNum >= maxStage) {
      trackCompleted = true;
    } else {
      nextStage = formatStageId(ws.track, stageNum + 1);
    }
  } else if (outcome === "repeat") {
    consecutiveApprovals = 0;
  } else {
    nextStage = formatStageId(ws.track, Math.max(1, stageNum - 1));
    consecutiveApprovals = 0;
    tightened = false;
  }

  const newState: ProgressState = {
    track: ws.track,
    current_stage: nextStage,
    consecutive_approvals: consecutiveApprovals,
    time_goal_tightened: tightened,
    placed_by_placement: currentState.placed_by_placement,
  };

  const now = new Date().toISOString();
  if (progressApplied) {
    progressMap.set(progressKey(studentId, ws.track), newState);
  }
  blocksHistory.push({
    id: nextMockUuid(),
    student_id: studentId,
    track: ws.track,
    stage_id: ws.stageId,
    origin: "paper",
    session_id: nextMockUuid(),
    worksheet_id: ws.id,
    seed: ws.seed,
    question_count: 20,
    correct_count: correctCount,
    total_seconds: totalSeconds,
    avg_seconds_per_question: Math.floor(totalSeconds / 20),
    outcome,
    engine_version: 3,
    created_at: now,
    updated_at: now,
    deleted_at: null,
  });

  ws.status = "graded";
  ws.gradedAt = now;
  ws.totalSeconds = totalSeconds;

  return {
    short_code: ws.shortCode,
    progress_applied: progressApplied,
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

export function mockGradePlacementWorksheet(
  studentId: string,
  worksheetId: string,
  submission: GradeSubmission,
  totalSeconds: number | null = null,
): PlacementResult {
  if (totalSeconds !== null && (totalSeconds < 1 || totalSeconds > 7200)) {
    throw new Error("Tempo total deve estar entre 1 e 7200 segundos.");
  }
  requireActiveStudent(studentId);
  const ws = worksheets.find((w) => w.id === worksheetId);
  if (!ws) throw new Error("Folha não encontrada.");
  if (ws.studentId !== studentId) {
    throw new Error("Esta folha pertence a outro aluno.");
  }
  if (ws.kind !== "placement") {
    throw new Error("Folha inválida para nivelamento.");
  }
  if (ws.status !== "pending") {
    throw new Error("Esta folha já foi corrigida anteriormente.");
  }

  const maxStage = TRACK_MAX_STAGE[ws.track];
  const expectedCount = maxStage * 4;
  const correctness: boolean[] = [];
  const storedItems: MockStoredPlacementGrading["items"] = [];

  if (submission.mode === "answers") {
    if (submission.answers.length !== expectedCount) {
      throw new Error(`Exige ${expectedCount} respostas.`);
    }
    const byPos = new Map(submission.answers.map((a) => [a.position, a]));
    for (const item of ws.items) {
      const raw = byPos.get(item.position)?.given_answer ?? "";
      const trimmed = raw.trim();
      const ok = trimmed.length > 0 && item.check(trimmed);
      correctness.push(ok);
      if (trimmed.length === 0) {
        storedItems.push({ position: item.position, status: "not_done" });
      } else {
        storedItems.push({
          position: item.position,
          status: ok ? "correct" : "wrong",
          given_answer: trimmed,
        });
      }
    }
  } else {
    if (submission.marks.length !== expectedCount) {
      throw new Error(`Exige ${expectedCount} marcações.`);
    }
    const byPos = new Map(submission.marks.map((m) => [m.position, m]));
    for (const item of ws.items) {
      const m = byPos.get(item.position);
      const notDone = Boolean(m?.not_done);
      const ok = notDone ? false : Boolean(m?.correct);
      correctness.push(ok);
      storedItems.push({
        position: item.position,
        status: notDone ? "not_done" : ok ? "correct" : "wrong",
      });
    }
  }

  let lastMasteredNum: number | null = null;
  for (let s = 0; s < maxStage; s++) {
    const chunk = correctness.slice(s * 4, s * 4 + 4);
    const hits = chunk.filter(Boolean).length;
    if (hits <= 2) break;
    lastMasteredNum = s + 1;
  }

  const placedNum =
    lastMasteredNum !== null ? Math.max(1, lastMasteredNum - 1) : 1;
  const placedStage = formatStageId(ws.track, placedNum);
  const lastMastered =
    lastMasteredNum !== null ? formatStageId(ws.track, lastMasteredNum) : null;

  progressMap.set(progressKey(studentId, ws.track), {
    track: ws.track,
    current_stage: placedStage,
    consecutive_approvals: 0,
    time_goal_tightened: false,
    placed_by_placement: true,
  });

  const now = new Date().toISOString();
  ws.status = "graded";
  ws.gradedAt = now;
  placementGradings.set(ws.id, {
    mode: submission.mode,
    graded_at: now,
    ...(totalSeconds !== null ? { total_seconds: totalSeconds } : {}),
    items: storedItems,
  });

  return {
    track: ws.track,
    placed_stage: placedStage,
    last_mastered: lastMastered,
    questions_asked: expectedCount,
  };
}

export function mockGetPlacementResult(
  worksheetId: string,
): PlacementResultDetail {
  const ws = worksheets.find((w) => w.id === worksheetId);
  if (!ws) {
    throw new Error(`Folha '${worksheetId}' não encontrada.`);
  }
  if (ws.kind !== "placement") {
    throw new Error("Esta folha não é de nivelamento.");
  }
  if (ws.status !== "graded") {
    throw new Error("Esta folha de nivelamento ainda não foi corrigida.");
  }

  const stored = placementGradings.get(ws.id);
  if (!stored) {
    const state = getOrInitialState(ws.studentId, ws.track);
    return {
      worksheet_id: ws.id,
      short_code: ws.shortCode,
      track: ws.track,
      graded_at: ws.gradedAt,
      mode: null,
      placed_stage: state.current_stage,
      last_mastered: null,
      not_done_count: 0,
      stages: [],
      items: [],
      details_available: false,
    };
  }

  const byPos = new Map(stored.items.map((it) => [it.position, it]));
  const items: PlacementResultItem[] = [];
  let notDoneCount = 0;

  for (const snap of ws.items) {
    const rec = byPos.get(snap.position);
    const status: PlacementItemStatus = rec?.status ?? "not_done";
    if (status === "not_done") {
      notDoneCount += 1;
    }
    items.push({
      position: snap.position,
      stage_id: snap.stageId,
      prompt: snap.prompt,
      expected_display: snap.expectedDisplay,
      ...(rec?.given_answer !== undefined
        ? { given_answer: rec.given_answer }
        : {}),
      status,
    });
  }

  const maxStage = TRACK_MAX_STAGE[ws.track];
  const stages: PlacementStageSummary[] = [];
  let lastMasteredNum: number | null = null;
  let stopped = false;

  for (let s = 0; s < maxStage; s++) {
    const chunk = items.slice(s * 4, s * 4 + 4);
    const stageId = chunk[0]?.stage_id ?? formatStageId(ws.track, s + 1);
    const correct = chunk.filter((it) => it.status === "correct").length;
    const answered = chunk.filter((it) => it.status !== "not_done").length;
    const mastered = !stopped && correct >= 3;
    if (mastered) {
      lastMasteredNum = s + 1;
    } else {
      stopped = true;
    }
    stages.push({
      stage_id: stageId,
      correct,
      answered,
      total: chunk.length,
      mastered,
    });
  }

  const placedNum =
    lastMasteredNum !== null ? Math.max(1, lastMasteredNum - 1) : 1;
  return {
    worksheet_id: ws.id,
    short_code: ws.shortCode,
    track: ws.track,
    graded_at: stored.graded_at || ws.gradedAt,
    mode: stored.mode,
    ...(stored.total_seconds !== undefined
      ? { total_seconds: stored.total_seconds }
      : {}),
    placed_stage: formatStageId(ws.track, placedNum),
    last_mastered:
      lastMasteredNum !== null
        ? formatStageId(ws.track, lastMasteredNum)
        : null,
    not_done_count: notDoneCount,
    stages,
    items,
    details_available: true,
  };
}

const MOCK_PDF_TRACK_SLUG: Record<Track, string> = {
  addition: "Soma",
  subtraction: "Subtracao",
  multiplication: "Multiplicacao",
  division: "Divisao",
  factors: "Multiplos-e-Divisores",
  fractions: "Fracoes",
  decimals: "Decimais",
  percent: "Porcentagem",
  powers: "Potencias-e-Raizes",
};

function mockPdfFileName(ws: MockWorksheetRecord, kind: PdfExportKind): string {
  const op = MOCK_PDF_TRACK_SLUG[ws.track];
  const suffix = kind === "answer_key" ? "_Gabarito" : "";
  if (ws.kind === "practice") {
    const num = parseStageNumber(ws.stageId ?? formatStageId(ws.track, 1));
    return `${op}_Nivel${String(num).padStart(2, "0")}_${ws.shortCode}${suffix}.pdf`;
  }
  return `Nivelamento_${op}_${ws.shortCode}${suffix}.pdf`;
}

export function mockGetPdfExportFolder(): string | null {
  return mockPdfExportFolder;
}

export function mockChoosePdfExportFolder(): string | null {
  mockPdfExportFolder =
    mockPdfExportFolder === "C:\\Degrau-PDFs"
      ? "C:\\Degrau-PDFs-Familia"
      : "C:\\Degrau-PDFs";
  return mockPdfExportFolder;
}

export function mockExportWorksheetPdfs(
  worksheetIds: string[],
  kind: PdfExportKind,
): PdfExportResult | null {
  if (worksheetIds.length === 0) {
    throw new Error("Selecione ao menos uma folha para exportar em PDF.");
  }
  if (!mockPdfExportFolder) {
    mockPdfExportFolder = "C:\\Degrau-PDFs";
  }
  const files = [];
  const seen = new Set<string>();
  for (const rawId of worksheetIds) {
    const id = rawId.trim();
    if (seen.has(id)) continue;
    seen.add(id);
    const ws = worksheets.find((w) => w.id === id);
    if (!ws) {
      throw new Error(`Folha '${id}' não encontrada.`);
    }
    files.push({
      file_name: mockPdfFileName(ws, kind),
      size_bytes: 42_150 + ws.questionCount * 320,
    });
  }
  return {
    folder: mockPdfExportFolder,
    files,
  };
}

export function mockSetTrackSheetsPerDay(
  studentId: string,
  track: Track,
  sheets: number | null,
): number | null {
  requireActiveStudent(studentId);
  if (sheets !== null) {
    if (!Number.isInteger(sheets) || sheets < 0 || sheets > 5) {
      throw new Error(
        "A quantidade de folhas por trilha deve estar entre 0 e 5.",
      );
    }
    sheetsPerDayOverrides.set(`${studentId}:${track}`, sheets);
    return sheets;
  }
  sheetsPerDayOverrides.delete(`${studentId}:${track}`);
  return null;
}

export function mockGetPaperPlan(
  studentId: string,
  tzOffsetMinutes: number,
): PaperPlan {
  requireActiveStudent(studentId);
  validateTzOffset(tzOffsetMinutes);
  const nowUnix = Math.floor(Date.now() / 1000);
  const localDay = localDayFromUnix(nowUnix, tzOffsetMinutes);
  const statuses = mockGetTrackStatus(studentId);
  const unlockedByTrack = new Map<Track, boolean>(
    statuses.map((s) => [s.track, s.unlocked]),
  );

  const studentBlocks = blocksHistory
    .filter((b) => b.student_id === studentId)
    .sort((a, b) => b.created_at.localeCompare(a.created_at));

  let completedBlocksToday = 0;
  let lastTrackToday: Track | null = null;
  const latestBlockByTrack = new Map<Track, BlockResultRecord>();
  for (const b of studentBlocks) {
    const bDay = localDayFromIso(b.created_at, tzOffsetMinutes);
    if (bDay === localDay) {
      completedBlocksToday += 1;
      if (lastTrackToday === null) {
        lastTrackToday = b.track;
      }
    }
    if (!latestBlockByTrack.has(b.track)) {
      latestBlockByTrack.set(b.track, b);
    }
  }

  interface AutoCandidate {
    track: Track;
    stageIndex: number;
    lastPracticeTs: number | null;
    fixedOrder: number;
  }

  const autoCandidates: AutoCandidate[] = [];
  const snapshots = ALL_TRACKS.map((track, fixedOrder) => {
    const unlocked = unlockedByTrack.get(track) ?? false;
    const prog = progressMap.get(progressKey(studentId, track));
    const hasProgress = prog !== undefined;
    const currentStage = prog?.current_stage ?? formatStageId(track, 1);
    const maxStage = TRACK_MAX_STAGE[track];
    const lastStage = formatStageId(track, maxStage);
    const lastBlock = latestBlockByTrack.get(track) ?? null;
    const trackCompleted =
      hasProgress &&
      currentStage === lastStage &&
      lastBlock !== null &&
      lastBlock.stage_id === currentStage &&
      lastBlock.outcome === "advance";
    const manualSheets =
      sheetsPerDayOverrides.get(`${studentId}:${track}`) ?? null;

    if (unlocked && hasProgress && !trackCompleted) {
      autoCandidates.push({
        track,
        stageIndex: parseStageNumber(currentStage),
        lastPracticeTs: lastBlock
          ? Math.floor(Date.parse(lastBlock.created_at) / 1000)
          : null,
        fixedOrder,
      });
    }

    return {
      track,
      unlocked,
      hasProgress,
      trackCompleted,
      currentStage,
      tightened: prog?.time_goal_tightened ?? false,
      manualSheets,
    };
  });

  const remaining = Math.max(0, dailyBlockCount - completedBlocksToday);
  const autoCounts = new Map<Track, number>();
  if (remaining > 0 && autoCandidates.length > 0) {
    const working = autoCandidates.map((c) => ({ ...c }));
    let virtualTs =
      working.reduce(
        (acc, c) =>
          c.lastPracticeTs !== null && c.lastPracticeTs > acc
            ? c.lastPracticeTs
            : acc,
        0,
      ) + 1;
    let prevChosen: Track | null = lastTrackToday;
    for (let step = 0; step < remaining; step += 1) {
      let pool =
        working.length >= 2 && prevChosen !== null
          ? working.filter((c) => c.track !== prevChosen)
          : [...working];
      if (pool.length === 0) pool = [...working];
      pool.sort((a, b) => {
        if (a.stageIndex !== b.stageIndex) return a.stageIndex - b.stageIndex;
        if (a.lastPracticeTs === null && b.lastPracticeTs !== null) return -1;
        if (a.lastPracticeTs !== null && b.lastPracticeTs === null) return 1;
        if (
          a.lastPracticeTs !== null &&
          b.lastPracticeTs !== null &&
          a.lastPracticeTs !== b.lastPracticeTs
        ) {
          return a.lastPracticeTs - b.lastPracticeTs;
        }
        return a.fixedOrder - b.fixedOrder;
      });
      const chosen = pool[0];
      autoCounts.set(chosen.track, (autoCounts.get(chosen.track) ?? 0) + 1);
      prevChosen = chosen.track;
      chosen.lastPracticeTs = virtualTs++;
    }
  }

  const tracks: PaperPlanTrack[] = snapshots.map((snap) => {
    const goalPerQ = goalSecondsFor(
      snap.track,
      parseStageNumber(snap.currentStage),
      snap.tightened,
    );
    const estimatedMinutes = Math.ceil((goalPerQ * 20) / 60);
    const source = snap.manualSheets !== null ? "parent" : "auto";
    const suggested = !snap.unlocked
      ? 0
      : snap.manualSheets !== null
        ? snap.manualSheets
        : (autoCounts.get(snap.track) ?? 0);

    const pendingToday = worksheets
      .filter(
        (w) =>
          w.studentId === studentId &&
          w.status === "pending" &&
          w.kind === "practice" &&
          w.track === snap.track &&
          w.stageId === snap.currentStage &&
          localDayFromIso(w.createdAt, tzOffsetMinutes) === localDay,
      )
      .sort(
        (a, b) =>
          a.createdAt.localeCompare(b.createdAt) ||
          a.shortCode.localeCompare(b.shortCode) ||
          a.id.localeCompare(b.id),
      )
      .map((w) => ({ worksheet_id: w.id, short_code: w.shortCode }));

    return {
      track: snap.track,
      unlocked: snap.unlocked,
      has_progress: snap.hasProgress,
      track_completed: snap.trackCompleted,
      current_stage: snap.currentStage,
      suggested_sheets: suggested,
      source,
      manual_sheets: snap.manualSheets,
      estimated_minutes_per_sheet: estimatedMinutes,
      pending_today: pendingToday,
    };
  });

  return {
    local_day: localDay,
    daily_block_count: dailyBlockCount,
    completed_blocks_today: completedBlocksToday,
    has_eligible_tracks: autoCandidates.length > 0,
    tracks,
  };
}

export function mockPrepareTodaySheets(
  studentId: string,
  track: Track,
  tzOffsetMinutes: number,
  count: number | null = null,
  forceNew = false,
): PrepareTodaySheetsResult {
  requireActiveStudent(studentId);
  validateTzOffset(tzOffsetMinutes);
  const status = mockGetTrackStatus(studentId).find((s) => s.track === track);
  if (!status?.unlocked) {
    throw new TrackLockedError(track);
  }
  const plan = mockGetPaperPlan(studentId, tzOffsetMinutes);
  const planTrack = plan.tracks.find((t) => t.track === track);
  let desiredCount: number;
  if (count !== null) {
    if (!Number.isInteger(count) || count < 1 || count > 5) {
      throw new Error("A quantidade de folhas deve estar entre 1 e 5.");
    }
    desiredCount = count;
  } else {
    const suggested = planTrack?.suggested_sheets ?? 1;
    desiredCount = suggested === 0 ? 1 : Math.min(5, suggested);
  }

  const reused = forceNew
    ? []
    : (planTrack?.pending_today ?? [])
        .slice(0, desiredCount)
        .map((p) => p.worksheet_id);
  const toCreate = Math.max(0, desiredCount - reused.length);
  const createdIds =
    toCreate > 0
      ? mockCreateWorksheets(
          studentId,
          track,
          planTrack?.current_stage ?? formatStageId(track, 1),
          toCreate,
        ).map((w) => w.worksheet_id)
      : [];

  return {
    worksheet_ids: [...reused, ...createdIds],
  };
}
