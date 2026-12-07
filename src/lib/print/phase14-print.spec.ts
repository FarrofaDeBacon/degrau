import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import type { AnswerKey, PrintableWorksheet } from "$lib/data";
import {
  mockCreatePlacementWorksheet,
  mockCreateStudent,
  mockGetAnswerKey,
  mockGradePlacementWorksheet,
  resetMockBackendState,
} from "$lib/data/mock-backend";
import FractionText from "$lib/ui/FractionText.svelte";
import PrintableWorksheetDoc from "$lib/ui/PrintableWorksheetDoc.svelte";
import WorksheetGradeForm from "$lib/ui/WorksheetGradeForm.svelte";
import { planPrintPages } from "./plan-pages";

setupI18n();

describe("Fase 14 — Impressão A5 retrato, paginação par, caixas de lacuna, algarismos e 'Parou aqui'", () => {
  beforeEach(() => {
    resetMockBackendState();
  });

  it("planPrintPages cumpre todas as invariantes para N = 1..130 e todos os exemplos obrigatórios", () => {
    expect(planPrintPages(0)).toEqual([]);
    expect(planPrintPages(-5)).toEqual([]);

    // Exemplos obrigatórios da especificação (pivô A5)
    expect(planPrintPages(20)).toEqual([10, 10]);
    expect(planPrintPages(28)).toEqual([7, 7, 7, 7]);
    expect(planPrintPages(32)).toEqual([8, 8, 8, 8]);
    expect(planPrintPages(36)).toEqual([9, 9, 9, 9]);
    expect(planPrintPages(48)).toEqual([8, 8, 8, 8, 8, 8]);
    expect(planPrintPages(64)).toEqual([8, 8, 8, 8, 8, 8, 8, 8]);
    expect(planPrintPages(10)).toEqual([5, 5]);
    expect(planPrintPages(4)).toEqual([2, 2]);

    for (let n = 1; n <= 130; n += 1) {
      const pages = planPrintPages(n);
      expect(pages.length, `N=${n}: total par`).toBeGreaterThanOrEqual(2);
      expect(pages.length % 2, `N=${n}: total par`).toBe(0);
      const sum = pages.reduce((acc, v) => acc + v, 0);
      expect(sum, `N=${n}: soma = N`).toBe(n);

      for (const count of pages) {
        expect(count, `N=${n}: <= 10 por página`).toBeLessThanOrEqual(10);
      }

      const maxPerPage = Math.max(...pages);
      const minPerPage = Math.min(...pages);
      expect(maxPerPage - minPerPage, `N=${n}: diff <= 1`).toBeLessThanOrEqual(
        1,
      );
    }
  });

  it("PrintableWorksheetDoc renderiza 2 páginas A5 (10 + 10) com Tempo-alvo na p.1, cabeçalho compacto na p.2, omite Tempo-alvo em snapshot antigo, omite '=' em layout blank e nunca expõe respostas", () => {
    const withTarget: PrintableWorksheet = {
      worksheet_id: "ws-t1",
      short_code: "F-0010",
      kind: "practice",
      student_name: "Lucas",
      track: "factors",
      stage_id: "factors.01",
      created_at: "2026-12-07T12:00:00Z",
      question_count: 20,
      target_minutes: 4,
      questions: Array.from({ length: 20 }, (_, i) => ({
        position: i + 1,
        prompt: `${(i + 1) * 2}, ${(i + 2) * 2}, ${(i + 3) * 2}, __`,
        answer_kind: "integer" as const,
        layout: "blank" as const,
      })),
    };

    const { container, unmount } = render(PrintableWorksheetDoc, {
      props: { worksheets: [withTarget] },
    });
    expect(screen.getAllByTestId("print-page")).toHaveLength(2);
    expect(screen.getByTestId("print-target-time")).toHaveTextContent(
      "Tempo-alvo: 4 min",
    );
    expect(screen.getByTestId("print-score-box")).toHaveTextContent(
      "Acertos ___ / 20",
    );
    expect(screen.getByTestId("print-page-counter")).toHaveTextContent(
      "página 1/2",
    );
    expect(screen.getByTestId("print-header-compact")).toHaveTextContent(
      "Lucas • F-0010 • página 2/2",
    );
    expect(screen.getByTestId("print-example-box")).toBeInTheDocument();

    // Layout blank: sem "=" e sem linha de resposta
    const q1 = screen.getByTestId("print-q-1");
    expect(q1.querySelector(".print-question-eq")).toBeNull();
    expect(q1.querySelector(".print-answer-line")).toBeNull();
    expect(q1.querySelector('[data-blank-box="true"]')).not.toBeNull();
    expect(container.textContent).not.toContain("expected_display");
    unmount();

    // Snapshot antigo (target_minutes ausente): cabeçalho sem tempo-alvo
    const legacySheet: PrintableWorksheet = {
      ...withTarget,
      worksheet_id: "ws-legacy",
      short_code: "F-0011",
      target_minutes: undefined,
    };
    render(PrintableWorksheetDoc, { props: { worksheets: [legacySheet] } });
    expect(screen.queryByTestId("print-target-time")).toBeNull();
  });

  it("FractionText renderiza caixa de lacuna para numerador, denominador, termo solto, misto e gabarito com resposta dentro", () => {
    const { container: cNum, unmount: uNum } = render(FractionText, {
      props: { text: "1/2 = __/4", printBlank: true },
    });
    const numBox = cNum.querySelector('[data-blank-kind="numerator"]');
    expect(numBox).not.toBeNull();
    expect(numBox?.textContent?.trim()).toBe("");
    uNum();

    const { container: cDen, unmount: uDen } = render(FractionText, {
      props: { text: "3/4 = 9/__", printBlank: true },
    });
    const denBox = cDen.querySelector('[data-blank-kind="denominator"]');
    expect(denBox).not.toBeNull();
    expect(denBox?.textContent?.trim()).toBe("");
    uDen();

    const { container: cSeq, unmount: uSeq } = render(FractionText, {
      props: { text: "28, __, 42, 49", printBlank: true },
    });
    const inlineBox = cSeq.querySelector('[data-blank-kind="inline"]');
    expect(inlineBox).not.toBeNull();
    expect(inlineBox?.textContent?.trim()).toBe("");
    uSeq();

    const { container: cMix, unmount: uMix } = render(FractionText, {
      props: { text: "8 8/9 = __/9", printBlank: true },
    });
    expect(cMix.querySelector('[data-fraction-kind="mixed"]')).not.toBeNull();
    expect(cMix.querySelector('[data-blank-kind="numerator"]')).not.toBeNull();
    uMix();

    const { container: cKey, unmount: uKey } = render(FractionText, {
      props: { text: "8 8/9 = __/9", printBlank: true, blankValue: "80" },
    });
    const filledBox = cKey.querySelector('[data-blank-kind="numerator"]');
    expect(filledBox).not.toBeNull();
    expect(filledBox?.textContent?.trim()).toBe("80");
    expect(filledBox?.className).toContain("math-blank-box-filled");
    uKey();
  });

  it("CSS efetivo mantém A5 em pé (@page sheet 148mm 210mm margin 0), algarismos do mesmo tamanho (1em), barra de 0,3mm com folga 1,5mm e caixa de lacuna >= 12mm x 8mm", async () => {
    const fsSpec = "node:fs";
    const fsMod = (await import(/* @vite-ignore */ fsSpec)) as {
      readFileSync: (filePath: string, encoding: string) => string;
    };
    const css = fsMod.readFileSync("src/app.css", "utf-8");

    expect(css).not.toContain("0.78em");
    expect(css).toMatch(/\.fraction-whole\s*\{[^}]*font-size:\s*1em;/);
    expect(css).toMatch(
      /\.fraction-num,\s*\.fraction-den\s*\{[^}]*font-size:\s*1em;/,
    );
    expect(css).toMatch(
      /\.fraction-bar\s*\{[^}]*border-top:\s*0\.3mm\s+solid\s+currentColor;[^}]*margin-block:\s*1\.5mm;/,
    );
    expect(css).toMatch(
      /\.math-blank-box\s*\{[^}]*min-width:\s*12mm;[^}]*min-height:\s*8mm;/,
    );
    expect(css).toMatch(
      /@page\s+sheet\s*\{[^}]*size:\s*148mm\s+210mm;[^}]*margin:\s*0;/,
    );
    expect(css).toMatch(
      /@page\s+answerkey\s*\{[^}]*size:\s*A4\s+portrait;[^}]*margin:\s*0;/,
    );
    expect(css).toMatch(
      /@page\s+report\s*\{[^}]*size:\s*A4\s+portrait;[^}]*margin:\s*0;/,
    );

    const styleEl = document.createElement("style");
    styleEl.textContent = css.replace(/@import[^;]+;/g, "");
    document.head.appendChild(styleEl);
    try {
      const { container } = render(FractionText, {
        props: { text: "2 3/5 × 4" },
      });
      const whole = container.querySelector<HTMLElement>(".fraction-whole");
      const num = container.querySelector<HTMLElement>(".fraction-num");
      const den = container.querySelector<HTMLElement>(".fraction-den");
      expect(whole).not.toBeNull();
      expect(num).not.toBeNull();
      expect(den).not.toBeNull();
      expect(getComputedStyle(num!).fontSize).toBe(
        getComputedStyle(whole!).fontSize,
      );
      expect(getComputedStyle(den!).fontSize).toBe(
        getComputedStyle(whole!).fontSize,
      );
    } finally {
      styleEl.remove();
    }
  });

  it("WorksheetGradeForm: 'Parou aqui' em nivelamento funciona nos modos Digitar e Marcar, mostra resumo, habilita salvar e mantém regra intacta em treino", async () => {
    const placementSheet: PrintableWorksheet = {
      worksheet_id: "ws-pl-stop",
      short_code: "F-0050",
      kind: "placement",
      student_name: "Lucas",
      track: "division",
      stage_id: null,
      created_at: "2026-12-07T12:00:00Z",
      question_count: 8,
      questions: Array.from({ length: 8 }, (_, i) => ({
        position: i + 1,
        prompt: `${(i + 1) * 2} \u00F7 2`,
        answer_kind: "integer" as const,
      })),
    };
    const key: AnswerKey = {
      worksheet_id: "ws-pl-stop",
      short_code: "F-0050",
      kind: "placement",
      stage_id: null,
      items: Array.from({ length: 8 }, (_, i) => ({
        position: i + 1,
        stage_id: i < 4 ? "division.01" : "division.02",
        expected_display: String(i + 1),
      })),
    };

    const onSubmitAns = vi.fn();
    const { unmount } = render(WorksheetGradeForm, {
      props: {
        worksheet: placementSheet,
        answerKey: key,
        onRequestAnswerKey: vi.fn(),
        onSubmit: onSubmitAns,
      },
    });

    for (let i = 1; i <= 4; i += 1) {
      await fireEvent.input(screen.getByTestId(`grade-ans-input-${i}`), {
        target: { value: String(i) },
      });
    }
    await fireEvent.click(screen.getByTestId("grade-stop-here-4"));

    expect(screen.getByTestId("grade-stopped-summary")).toHaveTextContent(
      "4 questões não feitas",
    );
    expect(screen.getByTestId("grade-not-done-5")).toHaveTextContent(
      "Não feita",
    );
    expect(screen.getByTestId("grade-submit-btn")).not.toBeDisabled();

    await fireEvent.click(screen.getByTestId("grade-submit-btn"));
    await fireEvent.click(screen.getByTestId("confirm-grade-submit-btn"));
    expect(onSubmitAns).toHaveBeenCalledWith(
      {
        mode: "answers",
        answers: [
          { position: 1, given_answer: "1" },
          { position: 2, given_answer: "2" },
          { position: 3, given_answer: "3" },
          { position: 4, given_answer: "4" },
          { position: 5, given_answer: "" },
          { position: 6, given_answer: "" },
          { position: 7, given_answer: "" },
          { position: 8, given_answer: "" },
        ],
      },
      null,
    );
    unmount();

    const onSubmitMarks = vi.fn();
    const { unmount: unmountMarks } = render(WorksheetGradeForm, {
      props: {
        worksheet: placementSheet,
        answerKey: key,
        onRequestAnswerKey: vi.fn(),
        onSubmit: onSubmitMarks,
      },
    });
    await fireEvent.click(screen.getByTestId("grade-mode-marks"));
    expect(screen.getByTestId("grade-submit-btn")).toBeDisabled();

    for (let i = 1; i <= 4; i += 1) {
      await fireEvent.click(screen.getByTestId(`grade-mark-ok-${i}`));
    }
    expect(screen.getByTestId("grade-submit-btn")).toBeDisabled();

    await fireEvent.click(screen.getByTestId("grade-stop-here-4"));
    expect(screen.getByTestId("grade-stopped-summary")).toHaveTextContent(
      "4 questões não feitas",
    );
    expect(screen.getByTestId("grade-submit-btn")).not.toBeDisabled();

    await fireEvent.click(screen.getByTestId("grade-submit-btn"));
    await fireEvent.click(screen.getByTestId("confirm-grade-submit-btn"));
    expect(onSubmitMarks).toHaveBeenCalledWith(
      {
        mode: "marks",
        marks: [
          { position: 1, correct: true },
          { position: 2, correct: true },
          { position: 3, correct: true },
          { position: 4, correct: true },
          { position: 5, correct: false },
          { position: 6, correct: false },
          { position: 7, correct: false },
          { position: 8, correct: false },
        ],
      },
      null,
    );
    unmountMarks();

    const practiceSheet: PrintableWorksheet = {
      ...placementSheet,
      worksheet_id: "ws-prac-no-stop",
      kind: "practice",
      stage_id: "division.01",
    };
    render(WorksheetGradeForm, {
      props: {
        worksheet: practiceSheet,
        answerKey: key,
        onRequestAnswerKey: vi.fn(),
        onSubmit: vi.fn(),
      },
    });
    expect(screen.queryByTestId("grade-stop-here-1")).toBeNull();
  });

  it("equivalência do nivelamento no mock: restante em branco (Digitar) === restante marcado errado (Marcar)", () => {
    const s1 = mockCreateStudent({ name: "Lucas" });
    const s2 = mockCreateStudent({ name: "Bia" });
    const ws1 = mockCreatePlacementWorksheet(s1.id, "addition");
    const ws2 = mockCreatePlacementWorksheet(s2.id, "addition");
    const key1 = mockGetAnswerKey(ws1.worksheet_id);
    const key2 = mockGetAnswerKey(ws2.worksheet_id);

    const stopAfter = 8;
    const resBlank = mockGradePlacementWorksheet(s1.id, ws1.worksheet_id, {
      mode: "answers",
      answers: key1.items.map((item, idx) => ({
        position: item.position,
        given_answer: idx < stopAfter ? item.expected_display : "",
      })),
    });
    const resWrong = mockGradePlacementWorksheet(s2.id, ws2.worksheet_id, {
      mode: "marks",
      marks: key2.items.map((item, idx) => ({
        position: item.position,
        correct: idx < stopAfter,
      })),
    });

    expect(resBlank).toEqual(resWrong);
    expect(resBlank.last_mastered).toBe("addition.02");
    expect(resBlank.placed_stage).toBe("addition.01");
  });
});
