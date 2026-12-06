import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import ptBR from "$lib/i18n/locales/pt-BR.json";
import "$lib/i18n";
import {
  getPanelRepository,
  getStudentRepository,
  setBackupRepository,
  setBlockRepository,
  setCatalogRepository,
  setDailyRepository,
  setPanelRepository,
  setPlacementRepository,
  setProgressRepository,
  setReportRepository,
  setStudentRepository,
  setSystemRepository,
  setWorksheetRepository,
  type PrintableWorksheet,
} from "$lib/data";
import { resetMockBackendState } from "$lib/data/mock-backend";
import { resetMockBackupState } from "$lib/data/mock-backup-repository";
import { resetMockPanelState } from "$lib/data/mock-panel-repository";
import { resetMockSystemState } from "$lib/data/mock-system-repository";
import { resolveErrorTagKey } from "$lib/panel/format";
import { panelSession } from "$lib/panel/session.svelte";
import {
  hasFractionTokens,
  parseFractionTokens,
} from "$lib/ui/fraction-parser";
import FractionText from "$lib/ui/FractionText.svelte";
import NumericInput from "$lib/ui/NumericInput.svelte";
import NumericKeypad from "$lib/ui/NumericKeypad.svelte";
import PrintableWorksheetDoc from "$lib/ui/PrintableWorksheetDoc.svelte";
import HomePage from "./+page.svelte";

vi.mock("$app/navigation", () => ({
  goto: vi.fn(),
}));

const FORBIDDEN_BLAME_WORDS = [
  "burro",
  "fracasso",
  "falhou",
  "errou feio",
  "péssimo",
  "horrível",
  "lento demais",
  "preguiça",
];

const PURE_DECIMAL_PROMPTS = [
  "0,8 + 0,5",
  "1,5 − 0,7",
  "1,25 + 0,75",
  "2,5 + 0,75",
  "3 − 0,4",
  "12,5 + 7,35",
  "45,6 − 18,25",
  "3,45 × 100",
  "0,125 × 1000",
  "345 ÷ 100",
  "12,3 ÷ 10",
  "0,3 × 4",
  "7 × 1,5",
  "0,3 × 0,4",
  "2,5 × 1,2",
  "1,2 ÷ 4",
  "4,55 ÷ 5",
  "3 ÷ 4",
  "7 ÷ 8",
  "0,6 ÷ 0,2",
  "3,6 ÷ 1,2",
  "99,9 − 0,05",
  "0,07 + 0,03",
  "8,4 ÷ 0,7",
];

describe("Fase 11 — Decimais: entrada, tecla ',', FractionText intacto, i18n e folha A4", () => {
  beforeEach(() => {
    setSystemRepository(null);
    setStudentRepository(null);
    setProgressRepository(null);
    setBlockRepository(null);
    setPlacementRepository(null);
    setDailyRepository(null);
    setWorksheetRepository(null);
    setBackupRepository(null);
    setPanelRepository(null);
    setReportRepository(null);
    setCatalogRepository(null);
    resetMockSystemState();
    resetMockBackendState();
    resetMockBackupState();
    resetMockPanelState();
    panelSession.clearToken();
  });

  it("FractionText nunca altera decimais com vírgula (>= 20 prompts) e continua empilhando __/10 e __/100", () => {
    expect(PURE_DECIMAL_PROMPTS.length).toBeGreaterThanOrEqual(20);

    for (const prompt of PURE_DECIMAL_PROMPTS) {
      const tokens = parseFractionTokens(prompt);
      expect(hasFractionTokens(tokens), `prompt="${prompt}"`).toBe(false);

      const { container, unmount } = render(FractionText, {
        props: { text: prompt },
      });
      expect(container.querySelector(".fraction-text")).toBeNull();
      expect(container.textContent).toBe(prompt);
      unmount();
    }

    // Etapas 01 e 02: decimal preservado intacto e __/10 ou __/100 empilhado com lacuna
    for (const blankPrompt of ["0,3 = __/10", "2,3 = __/10", "0,07 = __/100"]) {
      const { container, unmount } = render(FractionText, {
        props: { text: blankPrompt, interactiveBlank: true, blankValue: "?" },
      });
      expect(
        container.querySelectorAll('[data-fraction-kind="fraction"]').length,
      ).toBe(1);
      expect(
        container.querySelector('[data-testid="prompt-blank-box"]'),
      ).not.toBeNull();
      const prefix = blankPrompt.split(" = ")[0];
      expect(container.textContent).toContain(prefix);
      unmount();
    }
  });

  it("NumericInput com allowDecimal converte ponto em vírgula, limita a 1 separador e 9 dígitos", async () => {
    render(NumericInput, {
      props: {
        id: "dec-input",
        label: "Sua resposta",
        allowDecimal: true,
      },
    });

    const input = screen.getByLabelText("Sua resposta") as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "1.3" } });
    expect(input.value).toBe("1,3");

    await fireEvent.input(input, { target: { value: "1,25.8abc-!" } });
    expect(input.value).toBe("1,258");

    await fireEvent.input(input, { target: { value: "1234567890" } });
    expect(input.value).toBe("123456789");
  });

  it("NumericKeypad exibe tecla ',' SOMENTE quando allowDecimal=true (ausente em inteiro, resto e fração)", async () => {
    const onDigit = vi.fn();
    const onComma = vi.fn();
    const onBackspace = vi.fn();
    const onConfirm = vi.fn();

    const { unmount: u1 } = render(NumericKeypad, {
      props: { onDigit, onBackspace, onConfirm },
    });
    expect(screen.queryByTestId("keypad-comma")).toBeNull();
    u1();

    const { unmount: u2 } = render(NumericKeypad, {
      props: {
        allowRemainder: true,
        onDigit,
        onRemainder: vi.fn(),
        onBackspace,
        onConfirm,
      },
    });
    expect(screen.queryByTestId("keypad-comma")).toBeNull();
    u2();

    const { unmount: u3 } = render(NumericKeypad, {
      props: {
        allowFraction: true,
        onDigit,
        onSlash: vi.fn(),
        onSpace: vi.fn(),
        onBackspace,
        onConfirm,
      },
    });
    expect(screen.queryByTestId("keypad-comma")).toBeNull();
    u3();

    render(NumericKeypad, {
      props: {
        allowDecimal: true,
        onDigit,
        onComma,
        onBackspace,
        onConfirm,
      },
    });
    const commaBtn = screen.getByTestId("keypad-comma");
    expect(commaBtn).toHaveTextContent(",");
    await fireEvent.click(commaBtn);
    expect(onComma).toHaveBeenCalledTimes(1);
  });

  it("Home exibe 7 trilhas com Decimais bloqueada por pré-requisitos e liberável pelo painel", async () => {
    const studentRepo = getStudentRepository();
    const student = await studentRepo.createStudent({ name: "Lucas" });
    await studentRepo.setCurrentStudent(student.id);

    const { unmount } = render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-decimals")).toBeInTheDocument();
    });
    expect(screen.getByTestId("track-card-decimals")).toHaveAttribute(
      "data-locked",
      "true",
    );
    expect(screen.getByTestId("start-track-decimals")).toBeDisabled();
    unmount();

    const panelRepo = getPanelRepository();
    await panelRepo.setupParentPin("1234", "1234");
    const { token } = await panelRepo.unlockParentPanel("1234");
    await panelRepo.setTrackUnlocked(token, student.id, "decimals", true);

    render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-decimals")).toHaveAttribute(
        "data-locked",
        "false",
      );
    });
    expect(screen.getByTestId("start-track-decimals")).not.toBeDisabled();
  });

  it("PrintableWorksheetDoc renderiza folha de decimais (01 com __/10 empilhado e 05 pura) com caixa Exemplo", () => {
    const sheet: PrintableWorksheet = {
      worksheet_id: "ws-dec-1",
      short_code: "F-0200",
      kind: "practice",
      student_name: "Lucas",
      track: "decimals",
      stage_id: "decimals.01",
      created_at: "2026-12-06T12:00:00Z",
      question_count: 2,
      questions: [
        {
          position: 1,
          prompt: "2,3 = __/10",
          answer_kind: "integer",
          layout: "blank",
        },
        {
          position: 2,
          prompt: "0,8 + 0,5",
          answer_kind: "decimal",
          layout: "equation",
        },
      ],
    };

    render(PrintableWorksheetDoc, { props: { worksheets: [sheet] } });
    expect(screen.getByTestId("print-example-box")).toBeInTheDocument();
    const q1 = screen.getByTestId("print-q-1");
    expect(q1.querySelector(".print-fraction-blank")).not.toBeNull();
    expect(q1.textContent).toContain("2,3");

    const q2 = screen.getByTestId("print-q-2");
    expect(q2.textContent).toContain("0,8 + 0,5");
  });

  it("dicionário pt-BR da Fase 11 contém as 16 etapas, 16 exemplos exatos, 5 tags, rótulo calmo e zero linguagem culpabilizante", () => {
    expect(ptBR.track.decimals).toBe("Decimais");
    expect(ptBR.block.answerFormatDecimal).toBe("Escreva com vírgula");

    const decStages = ptBR.stage.decimals as Record<string, string>;
    expect(Object.keys(decStages)).toHaveLength(16);
    for (let i = 1; i <= 16; i++) {
      const nn = String(i).padStart(2, "0");
      expect(decStages[nn]).toBeTruthy();
      const exKey = `stage.decimals.${nn}.example` as keyof typeof ptBR;
      expect(typeof ptBR[exKey]).toBe("string");
      expect((ptBR[exKey] as string).length).toBeGreaterThan(15);
    }

    const newTags = [
      "decimal_fraction",
      "decimal_add",
      "decimal_shift",
      "decimal_mul",
      "decimal_div",
    ];
    for (const tag of newTags) {
      expect(resolveErrorTagKey(tag)).toBe(tag);
      const entry = (
        ptBR.errorTags as Record<string, { label: string; explanation: string }>
      )[tag];
      expect(entry?.label).toBeTruthy();
      expect(entry?.explanation).toBeTruthy();
    }

    const fullLower = JSON.stringify(ptBR).toLowerCase();
    for (const word of FORBIDDEN_BLAME_WORDS) {
      expect(fullLower).not.toContain(word);
    }
  });
});
