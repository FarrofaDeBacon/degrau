import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import type { PlacementResultDetail, PrintableWorksheet } from "$lib/data";
import PlacementResultView from "./PlacementResultView.svelte";
import WorksheetGradeForm from "./WorksheetGradeForm.svelte";
import {
  composeQuotientRemainder,
  parsePastedQuotientRemainder,
} from "./quotient-remainder";

setupI18n();

const MIXED_KINDS_WORKSHEET: PrintableWorksheet = {
  worksheet_id: "ws-qr-01",
  short_code: "F-0033",
  kind: "practice",
  student_name: "Bernardo",
  track: "division",
  stage_id: "division.03",
  created_at: "2026-12-18T10:00:00Z",
  question_count: 6,
  questions: [
    { position: 1, prompt: "29 ÷ 7", answer_kind: "quotient_remainder" },
    { position: 2, prompt: "74 ÷ 4", answer_kind: "quotient_remainder" },
    { position: 3, prompt: "40 ÷ 7", answer_kind: "quotient_remainder" },
    { position: 4, prompt: "75 ÷ 9", answer_kind: "quotient_remainder" },
    { position: 5, prompt: "12 + 5", answer_kind: "integer" },
    { position: 6, prompt: "1/2 + 1/4", answer_kind: "fraction" },
  ],
};

describe("PR A — Tempo na correção e campos separados [quociente] r [resto]", () => {
  it("composeQuotientRemainder e parsePastedQuotientRemainder cobrem todos os casos", () => {
    expect(composeQuotientRemainder("4", "1")).toBe("4 r 1");
    expect(composeQuotientRemainder("18", "0")).toBe("18 r 0");
    expect(composeQuotientRemainder("4", "")).toBe("4");
    expect(composeQuotientRemainder("", "3")).toBe(" r 3");
    expect(composeQuotientRemainder("", "")).toBe("");

    expect(parsePastedQuotientRemainder("5 r 2")).toEqual({
      quotient: "5",
      remainder: "2",
    });
    expect(parsePastedQuotientRemainder("5r2")).toEqual({
      quotient: "5",
      remainder: "2",
    });
    expect(parsePastedQuotientRemainder("  12 R 0 ")).toEqual({
      quotient: "12",
      remainder: "0",
    });
    expect(parsePastedQuotientRemainder("42")).toBeNull();
  });

  it("posiciona o campo Tempo total no topo, obrigatório no treino e opcional no nivelamento", async () => {
    const onSubmitPractice = vi.fn();
    const { unmount } = render(WorksheetGradeForm, {
      props: {
        worksheet: MIXED_KINDS_WORKSHEET,
        answerKey: null,
        onRequestAnswerKey: vi.fn(),
        onSubmit: onSubmitPractice,
      },
    });

    const timeSection = screen.getByTestId("grade-time-section");
    const answersGrid = screen.getByTestId("grade-answers-grid");
    expect(
      Boolean(
        timeSection.compareDocumentPosition(answersGrid) &
        Node.DOCUMENT_POSITION_FOLLOWING,
      ),
    ).toBe(true);

    expect(
      screen.getByTestId("grade-time-requirement-badge").textContent?.trim(),
    ).toBe("Obrigatório");
    expect(screen.getByTestId("grade-submit-btn")).toBeDisabled();

    await fireEvent.input(screen.getByTestId("grade-time-minutes"), {
      target: { value: "4" },
    });
    await fireEvent.input(screen.getByTestId("grade-time-seconds"), {
      target: { value: "20" },
    });
    expect(screen.getByTestId("grade-submit-btn")).not.toBeDisabled();
    unmount();

    // Nivelamento: opcional, permite salvar vazio OU com tempo válido, rejeita tempo inválido
    const placementSheet: PrintableWorksheet = {
      ...MIXED_KINDS_WORKSHEET,
      worksheet_id: "ws-pl-time",
      kind: "placement",
      stage_id: null,
    };
    const onSubmitPlacement = vi.fn();
    render(WorksheetGradeForm, {
      props: {
        worksheet: placementSheet,
        answerKey: null,
        onRequestAnswerKey: vi.fn(),
        onSubmit: onSubmitPlacement,
      },
    });

    expect(
      screen.getByTestId("grade-time-requirement-badge").textContent?.trim(),
    ).toBe("Opcional");
    expect(screen.getByTestId("grade-submit-btn")).not.toBeDisabled();

    // Tempo inválido (segundos >= 60) bloqueia e mostra alerta calmo
    await fireEvent.input(screen.getByTestId("grade-time-seconds"), {
      target: { value: "75" },
    });
    expect(screen.getByTestId("grade-time-invalid-error")).toBeVisible();
    expect(screen.getByTestId("grade-submit-btn")).toBeDisabled();

    // Tempo válido (7 min 15 s = 435 s) habilita e envia totalSeconds = 435
    await fireEvent.input(screen.getByTestId("grade-time-minutes"), {
      target: { value: "7" },
    });
    await fireEvent.input(screen.getByTestId("grade-time-seconds"), {
      target: { value: "15" },
    });
    expect(screen.queryByTestId("grade-time-invalid-error")).toBeNull();
    expect(screen.getByTestId("grade-submit-btn")).not.toBeDisabled();

    await fireEvent.click(screen.getByTestId("grade-submit-btn"));
    await fireEvent.click(screen.getByTestId("confirm-grade-submit-btn"));
    expect(onSubmitPlacement).toHaveBeenCalledWith(expect.anything(), 435);
  });

  it("renderiza [quociente] r [resto] com aria-labels, navegação r/espaço/Enter, colagem e mantém campo único nos demais kinds", async () => {
    const onSubmit = vi.fn();
    render(WorksheetGradeForm, {
      props: {
        worksheet: MIXED_KINDS_WORKSHEET,
        answerKey: null,
        onRequestAnswerKey: vi.fn(),
        onSubmit,
      },
    });

    const q1 = screen.getByTestId("grade-ans-q-1") as HTMLInputElement;
    const r1 = screen.getByTestId("grade-ans-r-1") as HTMLInputElement;
    expect(q1.getAttribute("aria-label")).toBe("Quociente");
    expect(r1.getAttribute("aria-label")).toBe("Resto");

    // Demais tipos (integer e fraction) mantêm o campo único
    expect(screen.getByTestId("grade-ans-input-5")).toBeVisible();
    expect(screen.getByTestId("grade-ans-input-6")).toBeVisible();

    // Q1: digita quociente, aperta 'r' (move foco para resto sem inserir 'r'), digita resto
    q1.focus();
    await fireEvent.input(q1, { target: { value: "4" } });
    await fireEvent.keyDown(q1, { key: "r" });
    expect(document.activeElement).toBe(r1);
    expect(q1.value).toBe("4");
    await fireEvent.input(r1, { target: { value: "1" } });

    // Enter no resto avança para o quociente da questão 2
    const q2 = screen.getByTestId("grade-ans-q-2") as HTMLInputElement;
    const r2 = screen.getByTestId("grade-ans-r-2") as HTMLInputElement;
    await fireEvent.keyDown(r1, { key: "Enter" });
    expect(document.activeElement).toBe(q2);

    // Q2: cola "18 r 2" no quociente -> preenche ambos
    await fireEvent.paste(q2, {
      clipboardData: {
        getData: () => "18 r 2",
      },
    });
    expect(q2.value).toBe("18");
    expect(r2.value).toBe("2");

    // Q3: só quociente preenchido; espaço move foco para resto
    const q3 = screen.getByTestId("grade-ans-q-3") as HTMLInputElement;
    const r3 = screen.getByTestId("grade-ans-r-3") as HTMLInputElement;
    await fireEvent.input(q3, { target: { value: "5" } });
    await fireEvent.keyDown(q3, { key: " " });
    expect(document.activeElement).toBe(r3);

    // Q4: ambos vazios => envia ""
    // Q5 e Q6: inteiro e fração
    await fireEvent.input(screen.getByTestId("grade-ans-input-5"), {
      target: { value: "17" },
    });
    await fireEvent.input(screen.getByTestId("grade-ans-input-6"), {
      target: { value: "3/4" },
    });

    await fireEvent.input(screen.getByTestId("grade-time-minutes"), {
      target: { value: "3" },
    });
    await fireEvent.click(screen.getByTestId("grade-submit-btn"));
    await fireEvent.click(screen.getByTestId("confirm-grade-submit-btn"));

    expect(onSubmit).toHaveBeenCalledWith(
      {
        mode: "answers",
        answers: [
          { position: 1, given_answer: "4 r 1" },
          { position: 2, given_answer: "18 r 2" },
          { position: 3, given_answer: "5" },
          { position: 4, given_answer: "" },
          { position: 5, given_answer: "17" },
          { position: 6, given_answer: "3/4" },
        ],
      },
      180,
    );
  });

  it("PlacementResultView exibe tempo opcional quando presente e omite quando ausente", () => {
    const baseDetail: PlacementResultDetail = {
      worksheet_id: "ws-pl-1",
      short_code: "F-0010",
      track: "addition",
      graded_at: "2026-12-18T10:00:00Z",
      mode: "answers",
      total_seconds: 750,
      placed_stage: "addition.01",
      last_mastered: "addition.01",
      not_done_count: 0,
      stages: [
        {
          stage_id: "addition.01",
          correct: 4,
          answered: 4,
          total: 4,
          mastered: true,
        },
      ],
      items: [],
      details_available: true,
    };

    const { unmount } = render(PlacementResultView, {
      props: {
        result: baseDetail,
        backLabel: "Voltar",
        onBack: vi.fn(),
      },
    });
    expect(
      screen.getByTestId("placement-result-duration").textContent,
    ).toContain("12 min 30 s");
    unmount();

    render(PlacementResultView, {
      props: {
        result: { ...baseDetail, total_seconds: null },
        backLabel: "Voltar",
        onBack: vi.fn(),
      },
    });
    expect(screen.queryByTestId("placement-result-duration")).toBeNull();
  });
});
