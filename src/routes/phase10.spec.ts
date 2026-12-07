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
  formatFractionAriaLabel,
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

const REAL_PROMPTS: Array<{
  prompt: string;
  expectFractions: number;
  expectMixed: number;
  ariaContains: string;
}> = [
  {
    prompt: "1/2 = __/4",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "1 sobre 2 igual a espaço sobre 4",
  },
  {
    prompt: "2/3 = __/9",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "2 sobre 3 igual a espaço sobre 9",
  },
  {
    prompt: "3/4 = 9/__",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "3 sobre 4 igual a 9 sobre espaço",
  },
  {
    prompt: "2/5 = 8/__",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "2 sobre 5 igual a 8 sobre espaço",
  },
  {
    prompt: "4/6",
    expectFractions: 1,
    expectMixed: 0,
    ariaContains: "4 sobre 6",
  },
  {
    prompt: "12/18",
    expectFractions: 1,
    expectMixed: 0,
    ariaContains: "12 sobre 18",
  },
  {
    prompt: "15/25",
    expectFractions: 1,
    expectMixed: 0,
    ariaContains: "15 sobre 25",
  },
  {
    prompt: "2/7 + 3/7",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "2 sobre 7 mais 3 sobre 7",
  },
  {
    prompt: "1/5 + 2/5",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "1 sobre 5 mais 2 sobre 5",
  },
  {
    prompt: "5/7 − 2/7",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "5 sobre 7 menos 2 sobre 7",
  },
  {
    prompt: "7/9 − 2/9",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "7 sobre 9 menos 2 sobre 9",
  },
  {
    prompt: "1/6 + 3/6",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "1 sobre 6 mais 3 sobre 6",
  },
  {
    prompt: "7/8 − 3/8",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "7 sobre 8 menos 3 sobre 8",
  },
  {
    prompt: "7/4",
    expectFractions: 1,
    expectMixed: 0,
    ariaContains: "7 sobre 4",
  },
  {
    prompt: "11/3",
    expectFractions: 1,
    expectMixed: 0,
    ariaContains: "11 sobre 3",
  },
  {
    prompt: "2 1/3 = __/3",
    expectFractions: 1,
    expectMixed: 1,
    ariaContains: "2 e 1 sobre 3 igual a espaço sobre 3",
  },
  {
    prompt: "3 2/5 = __/5",
    expectFractions: 1,
    expectMixed: 1,
    ariaContains: "3 e 2 sobre 5 igual a espaço sobre 5",
  },
  {
    prompt: "1 3/4",
    expectFractions: 0,
    expectMixed: 1,
    ariaContains: "1 e 3 sobre 4",
  },
  {
    prompt: "4 5/6",
    expectFractions: 0,
    expectMixed: 1,
    ariaContains: "4 e 5 sobre 6",
  },
  {
    prompt: "3/4 + 3/4",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "3 sobre 4 mais 3 sobre 4",
  },
  {
    prompt: "5/6 + 4/6",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "5 sobre 6 mais 4 sobre 6",
  },
  {
    prompt: "1/2 + 1/4",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "1 sobre 2 mais 1 sobre 4",
  },
  {
    prompt: "5/6 − 1/3",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "5 sobre 6 menos 1 sobre 3",
  },
  {
    prompt: "1/3 + 1/4",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "1 sobre 3 mais 1 sobre 4",
  },
  {
    prompt: "2/5 + 1/3",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "2 sobre 5 mais 1 sobre 3",
  },
  {
    prompt: "3/4 − 1/3",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "3 sobre 4 menos 1 sobre 3",
  },
  {
    prompt: "5/6 − 2/5",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "5 sobre 6 menos 2 sobre 5",
  },
  {
    prompt: "2/3 × 3/4",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "2 sobre 3 vezes 3 sobre 4",
  },
  {
    prompt: "3 × 2/5",
    expectFractions: 1,
    expectMixed: 0,
    ariaContains: "3 vezes 2 sobre 5",
  },
  {
    prompt: "2/5 × 4",
    expectFractions: 1,
    expectMixed: 0,
    ariaContains: "2 sobre 5 vezes 4",
  },
  {
    prompt: "3/4 ÷ 3/8",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "3 sobre 4 dividido por 3 sobre 8",
  },
  {
    prompt: "5/6 ÷ 2/3",
    expectFractions: 2,
    expectMixed: 0,
    ariaContains: "5 sobre 6 dividido por 2 sobre 3",
  },
];

describe("Fase 10 — Frações: FractionText, entrada única, NumericKeypad, i18n e folha A4", () => {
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

  it("FractionText renderiza >= 30 prompts reais com frações empilhadas, números mistos, operadores e aria-label acessível", () => {
    expect(REAL_PROMPTS.length).toBeGreaterThanOrEqual(30);

    for (const item of REAL_PROMPTS) {
      const tokens = parseFractionTokens(item.prompt);
      expect(hasFractionTokens(tokens)).toBe(true);
      const fracCount = tokens.filter((t) => t.kind === "fraction").length;
      const mixedCount = tokens.filter((t) => t.kind === "mixed").length;
      expect(fracCount, `prompt="${item.prompt}"`).toBe(item.expectFractions);
      expect(mixedCount, `prompt="${item.prompt}"`).toBe(item.expectMixed);

      const aria = formatFractionAriaLabel(tokens);
      expect(aria, `aria de "${item.prompt}"`).toContain(item.ariaContains);

      const { container, unmount } = render(FractionText, {
        props: { text: item.prompt },
      });
      const root = container.querySelector(".fraction-text");
      expect(root).not.toBeNull();
      expect(root?.getAttribute("aria-label")).toContain(item.ariaContains);
      expect(
        container.querySelectorAll('[data-fraction-kind="fraction"]').length,
      ).toBe(item.expectFractions + item.expectMixed);
      expect(
        container.querySelectorAll('[data-fraction-kind="mixed"]').length,
      ).toBe(item.expectMixed);
      unmount();
    }

    // Prompts sem fração (ex.: soma antiga) continuam renderização simples
    const plainTokens = parseFractionTokens("23 + 45");
    expect(hasFractionTokens(plainTokens)).toBe(false);
  });

  it("NumericKeypad exibe '/' e 'Espaço' SOMENTE quando allowFraction=true e omite para inteiro e quociente/resto", async () => {
    const onDigit = vi.fn();
    const onSlash = vi.fn();
    const onSpace = vi.fn();
    const onBackspace = vi.fn();
    const onConfirm = vi.fn();

    // 1. Inteiro: sem '/' e sem 'Espaço'
    const { unmount: u1 } = render(NumericKeypad, {
      props: { onDigit, onBackspace, onConfirm },
    });
    expect(screen.queryByTestId("keypad-slash")).toBeNull();
    expect(screen.queryByTestId("keypad-space")).toBeNull();
    u1();

    // 2. Quociente e resto: tem 'r', mas sem '/' e sem 'Espaço'
    const { unmount: u2 } = render(NumericKeypad, {
      props: {
        allowRemainder: true,
        onDigit,
        onRemainder: vi.fn(),
        onBackspace,
        onConfirm,
      },
    });
    expect(screen.getByTestId("keypad-remainder")).toBeInTheDocument();
    expect(screen.queryByTestId("keypad-slash")).toBeNull();
    expect(screen.queryByTestId("keypad-space")).toBeNull();
    u2();

    // 3. Fração / Misto: exibe '/' e 'Espaço' e dispara callbacks
    render(NumericKeypad, {
      props: {
        allowFraction: true,
        onDigit,
        onSlash,
        onSpace,
        onBackspace,
        onConfirm,
      },
    });
    const slashBtn = screen.getByTestId("keypad-slash");
    const spaceBtn = screen.getByTestId("keypad-space");
    expect(slashBtn).toBeInTheDocument();
    expect(spaceBtn).toBeInTheDocument();

    await fireEvent.click(slashBtn);
    await fireEvent.click(spaceBtn);
    expect(onSlash).toHaveBeenCalledTimes(1);
    expect(onSpace).toHaveBeenCalledTimes(1);
  });

  it("NumericInput com allowFraction aceita dígitos, no máximo uma '/' e um espaço, rejeitando letras e símbolos", async () => {
    render(NumericInput, {
      props: {
        id: "frac-input",
        label: "Sua resposta",
        allowFraction: true,
      },
    });

    const input = screen.getByLabelText("Sua resposta") as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "1 3/4" } });
    expect(input.value).toBe("1 3/4");

    await fireEvent.input(input, { target: { value: "1  3//4abc-!" } });
    expect(input.value).toBe("1 3/4");
  });

  it("Home exibe 6 trilhas incluindo Frações bloqueada por pré-requisitos e liberável pelo painel", async () => {
    const studentRepo = getStudentRepository();
    const student = await studentRepo.createStudent({ name: "Lucas" });
    await studentRepo.setCurrentStudent(student.id);

    const { unmount } = render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-fractions")).toBeInTheDocument();
    });
    expect(screen.getByTestId("track-card-fractions")).toHaveAttribute(
      "data-locked",
      "true",
    );
    expect(screen.getByTestId("start-track-fractions")).toBeDisabled();
    unmount();

    const panelRepo = getPanelRepository();
    await panelRepo.setupParentPin("1234", "1234");
    const { token } = await panelRepo.unlockParentPanel("1234");
    await panelRepo.setTrackUnlocked(token, student.id, "fractions", true);

    render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-fractions")).toHaveAttribute(
        "data-locked",
        "false",
      );
    });
    expect(screen.getByTestId("start-track-fractions")).not.toBeDisabled();
  });

  it("PrintableWorksheetDoc renderiza folha de frações com caixa Exemplo empilhada, frações empilhadas e lacuna empilhada em blank", () => {
    const sheet: PrintableWorksheet = {
      worksheet_id: "ws-frac-1",
      short_code: "F-0100",
      kind: "practice",
      student_name: "Lucas",
      track: "fractions",
      stage_id: "fractions.01",
      created_at: "2026-12-06T12:00:00Z",
      question_count: 2,
      questions: [
        {
          position: 1,
          prompt: "1/2 = __/4",
          answer_kind: "integer",
          layout: "blank",
        },
        {
          position: 2,
          prompt: "2/7 + 3/7",
          answer_kind: "fraction",
          layout: "equation",
        },
      ],
    };

    const { container } = render(PrintableWorksheetDoc, {
      props: { worksheets: [sheet] },
    });

    const pageEl = screen.getAllByTestId("print-page")[0];
    expect(pageEl.className).toContain("print-page-fractions");
    expect(screen.getByTestId("print-example-box")).toBeInTheDocument();
    expect(
      screen
        .getByTestId("print-example-box")
        .querySelectorAll('[data-fraction-kind="fraction"]').length,
    ).toBeGreaterThanOrEqual(2);

    const q1 = screen.getByTestId("print-q-1");
    expect(q1.querySelector(".print-fraction-blank")).not.toBeNull();
    expect(
      container.querySelectorAll('[data-fraction-kind="fraction"]').length,
    ).toBeGreaterThanOrEqual(6);
  });

  it("dicionário pt-BR da Fase 10 contém as 16 etapas, 16 exemplos, 8 tags, textos calmos de revisão e zero linguagem culpabilizante", () => {
    expect(ptBR.track.fractions).toBe("Frações");

    const fracStages = ptBR.stage.fractions as Record<string, string>;
    expect(Object.keys(fracStages)).toHaveLength(16);
    for (let i = 1; i <= 16; i++) {
      const nn = String(i).padStart(2, "0");
      expect(fracStages[nn]).toBeTruthy();
      const exKey = `stage.fractions.${nn}.example` as keyof typeof ptBR;
      expect(typeof ptBR[exKey]).toBe("string");
      expect((ptBR[exKey] as string).length).toBeGreaterThan(15);
    }

    const newTags = [
      "equiv",
      "simplify",
      "frac_same_den",
      "mixed",
      "frac_lcm",
      "frac_mul",
      "frac_div",
      "not_simplified",
    ];
    for (const tag of newTags) {
      expect(resolveErrorTagKey(tag)).toBe(tag);
      const entry = (
        ptBR.errorTags as Record<string, { label: string; explanation: string }>
      )[tag];
      expect(entry?.label).toBeTruthy();
      expect(entry?.explanation).toBeTruthy();
    }

    expect(ptBR.result.reviewReasonNotSimplified).toBe(
      "O valor está certo. Falta simplificar.",
    );
    expect(ptBR.result.reviewReasonWrongFormatMixed).toBe(
      "O valor está certo. Escreva como número misto.",
    );
    expect(ptBR.result.reviewReasonWrongFormatFraction).toBe(
      "O valor está certo. Escreva como fração.",
    );

    const fullLower = JSON.stringify(ptBR).toLowerCase();
    for (const word of FORBIDDEN_BLAME_WORDS) {
      expect(fullLower).not.toContain(word);
    }
  });
});
