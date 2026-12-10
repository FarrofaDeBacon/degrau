import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import type { PlacementResultDetail, PrintableWorksheet } from "$lib/data";
import PlacementResultView from "./PlacementResultView.svelte";
import WorksheetGradeForm from "./WorksheetGradeForm.svelte";

setupI18n();

const SAMPLE_POWERS_DETAIL: PlacementResultDetail = {
  worksheet_id: "ws-powers-01",
  short_code: "F-0042",
  track: "powers",
  graded_at: "2026-06-15T14:30:00Z",
  mode: "answers",
  placed_stage: "powers.02",
  last_mastered: "powers.01",
  not_done_count: 2,
  stages: [
    {
      stage_id: "powers.01",
      correct: 4,
      answered: 4,
      total: 4,
      mastered: true,
    },
    {
      stage_id: "powers.02",
      correct: 1,
      answered: 2,
      total: 4,
      mastered: false,
    },
  ],
  items: [
    {
      position: 1,
      stage_id: "powers.01",
      prompt: "6^2",
      expected_display: "36",
      given_answer: "36",
      status: "correct",
    },
    {
      position: 5,
      stage_id: "powers.02",
      prompt: "2^5",
      expected_display: "32",
      given_answer: "32",
      status: "correct",
    },
    {
      position: 6,
      stage_id: "powers.02",
      prompt: "√(3^2 + 4^2)",
      expected_display: "5",
      given_answer: "7",
      status: "wrong",
    },
    {
      position: 7,
      stage_id: "powers.02",
      prompt: "3/4 + 1/4",
      expected_display: "1",
      status: "not_done",
    },
    {
      position: 8,
      stage_id: "powers.02",
      prompt: "√49",
      expected_display: "7",
      status: "not_done",
    },
  ],
  details_available: true,
};

describe("PlacementResultView e marcação Parou aqui", () => {
  it("renderiza tabela por etapa com dominada, para treinar sem vermelho e parou aqui", () => {
    const onBack = vi.fn();
    render(PlacementResultView, {
      props: {
        result: SAMPLE_POWERS_DETAIL,
        backLabel: "Voltar às folhas",
        onBack,
      },
    });

    expect(screen.getByTestId("placement-result-title").textContent).toContain(
      "Resultado do nivelamento — Potências e raízes",
    );
    expect(
      screen.getByTestId("placement-result-starting-point").textContent,
    ).toContain("Ponto de partida: etapa 2");

    // Etapa 1 dominada
    const row1 = screen.getByTestId("placement-stage-row-powers.01");
    expect(row1.textContent).toContain("4 de 4");
    const badge1 = screen.getByTestId("placement-stage-badge-powers.01");
    expect(badge1.textContent?.trim()).toBe("dominada");
    expect(
      screen.queryByTestId("placement-stage-stopped-powers.01"),
    ).toBeNull();

    // Etapa 2 para treinar (sem vermelho agressivo!) + parou aqui
    const row2 = screen.getByTestId("placement-stage-row-powers.02");
    expect(row2.textContent).toContain("1 de 4");
    const badge2 = screen.getByTestId("placement-stage-badge-powers.02");
    expect(badge2.textContent?.trim()).toBe("para treinar");
    const badge2Wrapper = badge2.parentElement;
    expect(badge2Wrapper?.className).toContain("text-info");
    expect(badge2Wrapper?.className).not.toMatch(/red|danger|destructive/i);

    const stoppedBadge = screen.getByTestId(
      "placement-stage-stopped-powers.02",
    );
    expect(stoppedBadge.textContent?.trim()).toBe("parou aqui");
  });

  it("separa contas com erro e não feitas e renderiza frações, expoentes e raiz via FractionText", () => {
    const { container } = render(PlacementResultView, {
      props: {
        result: SAMPLE_POWERS_DETAIL,
        backLabel: "Voltar às folhas",
        onBack: vi.fn(),
      },
    });

    const wrongItem = screen.getByTestId("placement-wrong-item-6");
    expect(wrongItem.textContent).toContain("Digitado:");
    expect(wrongItem.textContent).toContain("7");
    expect(wrongItem.textContent).toContain("Esperado:");
    expect(wrongItem.textContent).toContain("5");
    expect(wrongItem.querySelector("sup.math-exp")).not.toBeNull();
    expect(wrongItem.textContent).toContain("√");

    const notDoneFrac = screen.getByTestId("placement-not-done-item-7");
    expect(notDoneFrac.querySelector(".fraction-stacked")).not.toBeNull();
    expect(notDoneFrac.textContent).toContain("Não feita");
    expect(notDoneFrac.textContent).toContain("Esperado:");

    const notDoneRoot = screen.getByTestId("placement-not-done-item-8");
    expect(notDoneRoot.textContent).toContain("√49");

    // Documento imprimível presente com a classe A4 dedicada
    expect(
      container.querySelector(".print-placement-result-doc"),
    ).not.toBeNull();
  });

  it("exibe aviso calmo e omite tabelas quando details_available é false", () => {
    render(PlacementResultView, {
      props: {
        result: {
          worksheet_id: "ws-legacy-01",
          short_code: "F-0003",
          track: "addition",
          graded_at: "2026-06-01T10:00:00Z",
          mode: null,
          placed_stage: "addition.04",
          last_mastered: null,
          not_done_count: 0,
          stages: [],
          items: [],
          details_available: false,
        },
        backLabel: "Voltar às folhas",
        onBack: vi.fn(),
      },
    });

    expect(
      screen.getByTestId("placement-result-starting-point").textContent,
    ).toContain("Ponto de partida: etapa 4");
    expect(
      screen.getByTestId("placement-result-no-details").textContent,
    ).toContain("Os detalhes deste nivelamento não foram guardados.");
    expect(screen.queryByTestId("placement-result-stages-card")).toBeNull();
    expect(screen.queryByTestId("placement-result-review-card")).toBeNull();
  });

  it("WorksheetGradeForm em modo Marcar envia not_done: true para questões após Parou aqui", async () => {
    const ws: PrintableWorksheet = {
      worksheet_id: "ws-pl-marks",
      short_code: "F-0077",
      kind: "placement",
      student_name: "Lucas",
      track: "addition",
      stage_id: null,
      created_at: "2026-06-15T12:00:00Z",
      question_count: 4,
      questions: [
        { position: 1, prompt: "2 + 1", answer_kind: "integer" },
        { position: 2, prompt: "3 + 1", answer_kind: "integer" },
        { position: 3, prompt: "4 + 1", answer_kind: "integer" },
        { position: 4, prompt: "5 + 1", answer_kind: "integer" },
      ],
    };

    const onSubmit = vi.fn();
    render(WorksheetGradeForm, {
      props: {
        worksheet: ws,
        answerKey: {
          worksheet_id: ws.worksheet_id,
          short_code: ws.short_code,
          kind: "placement",
          stage_id: null,
          items: [
            { position: 1, stage_id: "addition.01", expected_display: "3" },
            { position: 2, stage_id: "addition.01", expected_display: "4" },
            { position: 3, stage_id: "addition.01", expected_display: "5" },
            { position: 4, stage_id: "addition.01", expected_display: "6" },
          ],
        },
        onRequestAnswerKey: vi.fn(),
        onSubmit,
      },
    });

    await fireEvent.click(screen.getByTestId("grade-mode-marks"));
    await fireEvent.click(screen.getByTestId("grade-mark-ok-1"));
    await fireEvent.click(screen.getByTestId("grade-mark-err-2"));
    await fireEvent.click(screen.getByTestId("grade-stop-here-2"));

    await fireEvent.click(screen.getByTestId("grade-submit-btn"));
    await fireEvent.click(screen.getByTestId("confirm-grade-submit-btn"));

    expect(onSubmit).toHaveBeenCalledWith(
      {
        mode: "marks",
        marks: [
          { position: 1, correct: true },
          { position: 2, correct: false },
          { position: 3, correct: false, not_done: true },
          { position: 4, correct: false, not_done: true },
        ],
      },
      null,
    );
  });
});
