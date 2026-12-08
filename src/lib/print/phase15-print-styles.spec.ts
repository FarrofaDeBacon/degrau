import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/svelte";
import { setupI18n } from "$lib/i18n";
import {
  derivePrintParts,
  planPrintPages,
  splitDecimalOperand,
  stageAlignsDecimalComma,
  stageHasRemainder,
  stagePrintStyle,
  stageQuestionsPerPage,
} from "./index";
import StackedQuestionCell from "$lib/ui/StackedQuestionCell.svelte";
import LongDivisionQuestionCell from "$lib/ui/LongDivisionQuestionCell.svelte";
import PrintableWorksheetDoc from "$lib/ui/PrintableWorksheetDoc.svelte";
import type { PrintableWorksheet } from "$lib/data";

setupI18n();

function makePracticeWorksheet(
  stageId: string,
  track: PrintableWorksheet["track"],
  prompts: string[],
  answerKind: PrintableWorksheet["questions"][number]["answer_kind"] = "integer",
): PrintableWorksheet {
  const style = stagePrintStyle(stageId);
  return {
    worksheet_id: `ws-${stageId}`,
    short_code: "F-0010",
    kind: "practice",
    student_name: "Lucas",
    track,
    stage_id: stageId,
    created_at: "2026-12-07T12:00:00Z",
    question_count: prompts.length,
    target_minutes: 7,
    print_style: style,
    questions: prompts.map((prompt, idx) => ({
      position: idx + 1,
      prompt,
      answer_kind: answerKind,
      layout: "equation",
      parts: derivePrintParts(stageId, prompt),
    })),
  };
}

describe("Fase 15 — Contas armadas (stacked) e chave de divisão (long_division)", () => {
  it("classifica corretamente print_style, alinhamento de vírgula e derivação de parts", () => {
    expect(stagePrintStyle("addition.04")).toBe("horizontal");
    expect(stagePrintStyle("addition.05")).toBe("stacked");
    expect(stagePrintStyle("subtraction.04")).toBe("horizontal");
    expect(stagePrintStyle("subtraction.09")).toBe("stacked");
    expect(stagePrintStyle("multiplication.05")).toBe("horizontal");
    expect(stagePrintStyle("multiplication.06")).toBe("stacked");
    expect(stagePrintStyle("multiplication.07")).toBe("stacked");
    expect(stagePrintStyle("division.01")).toBe("horizontal");
    expect(stagePrintStyle("division.02")).toBe("long_division");
    expect(stagePrintStyle("division.05")).toBe("long_division");
    expect(stagePrintStyle("decimals.04")).toBe("horizontal");
    expect(stagePrintStyle("decimals.05")).toBe("stacked");
    expect(stagePrintStyle("decimals.09")).toBe("stacked");
    expect(stagePrintStyle("decimals.10")).toBe("horizontal");
    expect(stagePrintStyle("decimals.12")).toBe("stacked");
    expect(stagePrintStyle("decimals.13")).toBe("stacked");
    expect(stagePrintStyle("decimals.14")).toBe("horizontal");
    expect(stagePrintStyle("factors.03")).toBe("horizontal");
    expect(stagePrintStyle("fractions.05")).toBe("horizontal");
    expect(stagePrintStyle("percent.05")).toBe("horizontal");
    expect(stagePrintStyle("powers.05")).toBe("horizontal");

    expect(stageAlignsDecimalComma("decimals.05")).toBe(true);
    expect(stageAlignsDecimalComma("decimals.09")).toBe(true);
    expect(stageAlignsDecimalComma("decimals.12")).toBe(false);
    expect(stageAlignsDecimalComma("decimals.13")).toBe(false);

    expect(stageHasRemainder("division.02")).toBe(false);
    expect(stageHasRemainder("division.03")).toBe(true);
    expect(stageHasRemainder("division.04")).toBe(false);
    expect(stageHasRemainder("division.05")).toBe(true);

    // Operando com mais algarismos vai para cima em + e ×; empate preserva ordem
    expect(derivePrintParts("addition.05", "7 + 45")).toEqual({
      operator: "+",
      operands: ["45", "7"],
    });
    expect(derivePrintParts("addition.07", "23 + 45")).toEqual({
      operator: "+",
      operands: ["23", "45"],
    });
    expect(derivePrintParts("multiplication.06", "6 × 34")).toEqual({
      operator: "×",
      operands: ["34", "6"],
    });
    // Subtração mantém minuendo sempre em cima
    expect(derivePrintParts("subtraction.06", "42 − 7")).toEqual({
      operator: "−",
      operands: ["42", "7"],
    });
    expect(derivePrintParts("decimals.08", "3 − 0,45")).toEqual({
      operator: "−",
      operands: ["3", "0,45"],
    });
    // Divisão mantém [dividendo, divisor]
    expect(derivePrintParts("division.03", "85 ÷ 4")).toEqual({
      operator: "÷",
      operands: ["85", "4"],
    });
    expect(derivePrintParts("addition.04", "8 + 5")).toBeNull();

    expect(stageQuestionsPerPage("multiplication.07")).toBe(20);
    expect(stageQuestionsPerPage("decimals.13")).toBe(20);
    expect(stageQuestionsPerPage("multiplication.06")).toBe(20);
    expect(stageQuestionsPerPage("addition.09")).toBe(20);
    expect(stageQuestionsPerPage("decimals.12")).toBe(20);

    // planPrintPages respeita maxPerPage customizado (ex.: 6) e padrão (20)
    expect(planPrintPages(20, 20)).toEqual([20]);
    expect(planPrintPages(20, 6)).toEqual([5, 5, 5, 5]);
    expect(planPrintPages(12, 6)).toEqual([6, 6]);
    for (let n = 1; n <= 60; n += 1) {
      const plan = planPrintPages(n, 6);
      expect(plan.length).toBeGreaterThanOrEqual(1);
      expect(plan.reduce((acc, x) => acc + x, 0)).toBe(n);
      expect(Math.max(...plan)).toBeLessThanOrEqual(6);
      expect(Math.max(...plan) - Math.min(...plan)).toBeLessThanOrEqual(1);
    }

    expect(splitDecimalOperand("12,35")).toEqual({
      intPart: "12",
      hasComma: true,
      fracPart: "35",
    });
    expect(splitDecimalOperand("3")).toEqual({
      intPart: "3",
      hasComma: false,
      fracPart: "",
    });
  });

  it("StackedQuestionCell renderiza conta inteira armada (operador, algarismos, risco e espaço de resposta)", () => {
    const { container } = render(StackedQuestionCell, {
      props: {
        position: 3,
        parts: { operator: "+", operands: ["345", "78"] },
        alignDecimal: false,
        isTwoByTwo: false,
      },
    });

    expect(screen.getByTestId("stacked-num")).toHaveTextContent("3.");
    expect(screen.getByTestId("stacked-operator")).toHaveTextContent("+");
    expect(screen.getByTestId("stacked-rule")).toBeInTheDocument();
    expect(screen.getByTestId("stacked-answer-space")).toBeInTheDocument();
    expect(
      container.querySelector('[data-stacked-operand="0"]'),
    ).toHaveTextContent("345");
    expect(
      container.querySelector('[data-stacked-operand="1"]'),
    ).toHaveTextContent("78");
  });

  it("StackedQuestionCell com vírgulas alinhadas preserva operando inteiro sem acrescentar zeros", () => {
    const { container } = render(StackedQuestionCell, {
      props: {
        position: 5,
        parts: { operator: "−", operands: ["3", "0,45"] },
        alignDecimal: true,
      },
    });

    expect(screen.getByTestId("stacked-operator")).toHaveTextContent("−");
    expect(container.querySelector('[data-stacked-int="0"]')).toHaveTextContent(
      "3",
    );
    expect(container.querySelector('[data-stacked-comma="0"]')).toBeNull();
    expect(container.querySelector('[data-stacked-frac="0"]')).toBeNull();
    expect(container.querySelector('[data-stacked-int="1"]')).toHaveTextContent(
      "0",
    );
    expect(
      container.querySelector('[data-stacked-comma="1"]'),
    ).toHaveTextContent(",");
    expect(
      container.querySelector('[data-stacked-frac="1"]'),
    ).toHaveTextContent("45");
  });

  it("LongDivisionQuestionCell renderiza chave brasileira com e sem caixinha 'resto'", () => {
    const exact = render(LongDivisionQuestionCell, {
      props: {
        position: 1,
        parts: { operator: "÷", operands: ["144", "6"] },
        showRemainderBox: false,
      },
    });

    expect(exact.getByTestId("long-div-num")).toHaveTextContent("1.");
    expect(exact.getByTestId("long-div-dividend")).toHaveTextContent("144");
    expect(exact.getByTestId("long-div-divisor")).toHaveTextContent("6");
    expect(exact.getByTestId("long-div-work-space")).toBeInTheDocument();
    expect(exact.getByTestId("long-div-quotient-space")).toBeInTheDocument();
    expect(exact.queryByTestId("long-div-remainder")).toBeNull();
    exact.unmount();

    const rem = render(LongDivisionQuestionCell, {
      props: {
        position: 2,
        parts: { operator: "÷", operands: ["85", "4"] },
        showRemainderBox: true,
      },
    });

    expect(rem.getByTestId("long-div-remainder")).toHaveTextContent("resto");
    expect(rem.getByTestId("long-div-remainder-box")).toBeInTheDocument();
  });

  it("PrintableWorksheetDoc escolhe a grade correta por estilo em treino e mistura estilos no nivelamento", () => {
    const stackedWs = makePracticeWorksheet(
      "addition.08",
      "addition",
      Array.from({ length: 20 }, (_, i) => `${25 + i} + ${17 + i}`),
    );
    const r1 = render(PrintableWorksheetDoc, {
      props: { worksheets: [stackedWs] },
    });
    const stackedPages = r1.getAllByTestId("print-page");
    expect(stackedPages).toHaveLength(1);
    expect(stackedPages[0]).toHaveAttribute("data-print-style", "stacked");
    expect(
      stackedPages[0].querySelector('[data-grid-style="stacked"]'),
    ).not.toBeNull();
    expect(stackedPages[0].querySelectorAll(".stacked-cell")).toHaveLength(20);
    r1.unmount();

    const longDivWs = makePracticeWorksheet(
      "division.03",
      "division",
      Array.from({ length: 20 }, (_, i) => `${31 + i} ÷ 4`),
      "quotient_remainder",
    );
    const r2 = render(PrintableWorksheetDoc, {
      props: { worksheets: [longDivWs] },
    });
    const divPages = r2.getAllByTestId("print-page");
    expect(divPages).toHaveLength(1);
    expect(divPages[0]).toHaveAttribute("data-print-style", "long_division");
    expect(divPages[0].querySelectorAll(".long-div-cell")).toHaveLength(20);
    expect(
      divPages[0].querySelectorAll('[data-testid="long-div-remainder"]'),
    ).toHaveLength(20);
    r2.unmount();

    // Nivelamento de divisão: 4 fatos básicos horizontais + 16 divisões na chave na mesma folha A4
    const placementDivWs: PrintableWorksheet = {
      worksheet_id: "ws-pl-div",
      short_code: "F-0099",
      kind: "placement",
      student_name: "Lucas",
      track: "division",
      stage_id: null,
      created_at: "2026-12-07T12:00:00Z",
      question_count: 20,
      print_style: "horizontal",
      questions: Array.from({ length: 20 }, (_, i) => {
        const isStage1 = i < 4;
        const hasRem = (i >= 8 && i < 12) || i >= 16;
        return {
          position: i + 1,
          prompt: isStage1 ? `${(i + 2) * 3} ÷ 3` : `${40 + i} ÷ 4`,
          answer_kind: hasRem ? "quotient_remainder" : "integer",
          layout: "equation",
          ...(isStage1
            ? {}
            : { parts: { operator: "÷", operands: [String(40 + i), "4"] } }),
        };
      }),
    };
    const r3 = render(PrintableWorksheetDoc, {
      props: { worksheets: [placementDivWs] },
    });
    const plDivPages = r3.getAllByTestId("print-page");
    expect(plDivPages).toHaveLength(1);
    expect(plDivPages[0]).toHaveAttribute("data-print-style", "mixed");
    expect(plDivPages[0].querySelectorAll(".print-question")).toHaveLength(4);
    expect(plDivPages[0].querySelectorAll(".long-div-cell")).toHaveLength(16);
    expect(
      plDivPages[0].querySelectorAll('[data-testid="long-div-remainder"]'),
    ).toHaveLength(8);
    r3.unmount();

    // Nivelamento de soma: pág. 1 = 16 horizontais (etapas 1..4), pág. 2 = 20 armadas (etapas 5..9)
    const placementAddWs: PrintableWorksheet = {
      worksheet_id: "ws-pl-add",
      short_code: "F-0100",
      kind: "placement",
      student_name: "Lucas",
      track: "addition",
      stage_id: null,
      created_at: "2026-12-07T12:00:00Z",
      question_count: 36,
      print_style: "horizontal",
      questions: Array.from({ length: 36 }, (_, i) => {
        const isStacked = i >= 16;
        return {
          position: i + 1,
          prompt: isStacked ? `${120 + i} + ${230 + i}` : `${(i % 9) + 1} + 2`,
          answer_kind: "integer",
          layout: "equation",
          ...(isStacked
            ? {
                parts: {
                  operator: "+",
                  operands: [String(120 + i), String(230 + i)],
                },
              }
            : {}),
        };
      }),
    };
    const r4 = render(PrintableWorksheetDoc, {
      props: { worksheets: [placementAddWs] },
    });
    const plAddPages = r4.getAllByTestId("print-page");
    expect(plAddPages).toHaveLength(2);
    expect(plAddPages[0]).toHaveAttribute("data-print-style", "horizontal");
    expect(plAddPages[0].querySelectorAll(".print-question")).toHaveLength(16);
    expect(plAddPages[1]).toHaveAttribute("data-print-style", "stacked");
    expect(plAddPages[1].querySelectorAll(".stacked-cell")).toHaveLength(20);
    r4.unmount();

    // Multiplicação 2×2 (multiplication.07 e decimals.13): 1 folha A4 (4×5, 20 contas) com espaço >= 28 mm
    for (const [stageId, track, samplePrompt] of [
      ["multiplication.07", "multiplication", "34 × 27"],
      ["decimals.13", "decimals", "2,4 × 1,5"],
    ] as const) {
      const ws2x2 = makePracticeWorksheet(
        stageId,
        track,
        Array.from({ length: 20 }, () => samplePrompt),
      );
      ws2x2.questions_per_page = 20;
      const r2x2 = render(PrintableWorksheetDoc, {
        props: { worksheets: [ws2x2] },
      });
      const pages2x2 = r2x2.getAllByTestId("print-page");
      expect(pages2x2).toHaveLength(1);
      const grid = pages2x2[0].querySelector('[data-grid-style="stacked"]');
      expect(grid).toHaveAttribute("data-grid-cols", "4");
      expect(grid).toHaveAttribute("data-grid-rows", "5");
      expect(pages2x2[0].querySelectorAll(".stacked-cell")).toHaveLength(20);
      r2x2.unmount();
    }
  });
});
