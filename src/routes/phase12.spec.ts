import { render, screen, waitFor } from "@testing-library/svelte";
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

const PURE_PERCENT_PROMPTS = [
  "35%",
  "5%",
  "50%",
  "25%",
  "75%",
  "10% × 80",
  "50% × 240",
  "25% × 36",
  "75% × 120",
  "30% × 50",
  "70% × 400",
  "15% × 40",
  "85% × 200",
  "12% × 50",
  "35% × 50",
  "80 + 25%",
  "200 + 10%",
  "80 − 25%",
  "160 − 50%",
  "50 + 15%",
  "90 − 12%",
];

const BLANK_PERCENT_PROMPTS = [
  "0,35 = __%",
  "0,05 = __%",
  "0,5 = __%",
  "25% × __ = 20",
  "75% × __ = 60",
];

const FRACTION_BLANK_PERCENT_PROMPTS = [
  "1/4 = __%",
  "3/5 = __%",
  "20/80 = __%",
  "15/25 = __%",
];

const EXACT_PERCENT_EXAMPLES: Record<string, string> = {
  "01": "Por cento quer dizer 'por 100'. Para virar decimal, divida por 100. Exemplo: 35% = 0,35 e 5% = 0,05.",
  "02": "Para virar porcentagem, multiplique por 100. Exemplo: 0,35 = 35% e 0,5 = 50%.",
  "03": "p% é p/100; depois simplifique. Exemplo: 25% = 25/100 = 1/4.",
  "04": "Faça uma fração equivalente com 100 embaixo. Exemplo: 1/4 = 25/100 = 25%.",
  "05": "10% é a décima parte e 50% é a metade. Exemplo: 10% × 80 = 8 e 50% × 80 = 40 (lê-se 10% de 80).",
  "06": "25% é a quarta parte e 75% são três quartas. Exemplo: 25% × 36 = 9 e 75% × 36 = 27.",
  "07": "Ache 10% e multiplique. Exemplo: 30% × 50 = 3 × 5 = 15.",
  "08": "Some 10% com 5% (5% é a metade de 10%). Exemplo: 15% × 40 = 4 + 2 = 6.",
  "09": "Porcentagem de um número = número × p ÷ 100. Exemplo: 12% × 50 = 6.",
  "10": "Pode dar decimal. Exemplo: 35% × 50 = 17,5.",
  "11": "Use fração equivalente com 100. Exemplo: 20/80 = 1/4 = 25%.",
  "12": "Calcule a porcentagem e some. Exemplo: 80 + 25% = 80 + 20 = 100.",
  "13": "Calcule a porcentagem e subtraia. Exemplo: 80 − 25% = 80 − 20 = 60.",
  "14": "Mesmo cálculo; o resultado pode ser decimal. Exemplo: 50 + 15% = 50 + 7,5 = 57,5.",
  "15": "Se 25% do total é 20, o total é 4 vezes isso. Exemplo: 25% × __ = 20 → 80.",
};

describe("Fase 12 — Porcentagem: FractionText simbólico, catálogo 8 trilhas, i18n e folha A4", () => {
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

  it("FractionText preserva '%' e '+ p%' / '− p%' (>= 20 prompts), empilha 'a/b' em 'a/b = __%' e mantém '__%' e 'p% × __ = r' como lacuna sem regressão", () => {
    const totalTested =
      PURE_PERCENT_PROMPTS.length +
      BLANK_PERCENT_PROMPTS.length +
      FRACTION_BLANK_PERCENT_PROMPTS.length;
    expect(totalTested).toBeGreaterThanOrEqual(25);

    // 1. Prompts simbólicos sem fração nem lacuna permanecem texto intacto
    for (const prompt of PURE_PERCENT_PROMPTS) {
      const tokens = parseFractionTokens(prompt);
      expect(hasFractionTokens(tokens), `prompt="${prompt}"`).toBe(false);

      const { container, unmount } = render(FractionText, {
        props: { text: prompt },
      });
      expect(container.querySelector(".fraction-text")).toBeNull();
      expect(container.textContent).toBe(prompt);
      unmount();
    }

    // 2. Prompts com lacuna (0,35 = __% e 25% × __ = 20): lacuna interativa preservando '%'
    for (const prompt of BLANK_PERCENT_PROMPTS) {
      const tokens = parseFractionTokens(prompt);
      expect(tokens.some((t) => t.kind === "blank")).toBe(true);
      expect(hasFractionTokens(tokens)).toBe(false);

      const { container, unmount } = render(FractionText, {
        props: { text: prompt, interactiveBlank: true, blankValue: "?" },
      });
      expect(
        container.querySelector('[data-testid="prompt-blank-box"]'),
      ).not.toBeNull();
      expect(container.textContent).toContain("%");
      unmount();
    }

    // 3. Prompts com fração + lacuna percentual ("a/b = __%"): a/b empilhado + lacuna + '%'
    for (const prompt of FRACTION_BLANK_PERCENT_PROMPTS) {
      const tokens = parseFractionTokens(prompt);
      expect(hasFractionTokens(tokens)).toBe(true);
      expect(tokens.some((t) => t.kind === "blank")).toBe(true);
      expect(tokens[tokens.length - 1]).toEqual({ kind: "text", value: "%" });

      const { container, unmount } = render(FractionText, {
        props: { text: prompt, interactiveBlank: true, blankValue: "?" },
      });
      expect(
        container.querySelectorAll('[data-fraction-kind="fraction"]').length,
      ).toBe(1);
      expect(
        container.querySelector('[data-testid="prompt-blank-box"]'),
      ).not.toBeNull();
      expect(container.textContent).toContain("%");
      unmount();
    }

    // 4. Sem regressão em frações e decimais
    expect(hasFractionTokens(parseFractionTokens("2/3 + 1/4"))).toBe(true);
    expect(hasFractionTokens(parseFractionTokens("0,8 + 0,5"))).toBe(false);
    expect(hasFractionTokens(parseFractionTokens("2,3 = __/10"))).toBe(true);
  });

  it("Home exibe 8 trilhas com Porcentagem bloqueada por pré-requisitos e liberável pelo painel", async () => {
    const studentRepo = getStudentRepository();
    const student = await studentRepo.createStudent({ name: "Helena" });
    await studentRepo.setCurrentStudent(student.id);

    const { unmount } = render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-percent")).toBeInTheDocument();
    });
    expect(screen.getByTestId("track-card-percent")).toHaveAttribute(
      "data-locked",
      "true",
    );
    expect(screen.getByTestId("start-track-percent")).toBeDisabled();
    unmount();

    const panelRepo = getPanelRepository();
    await panelRepo.setupParentPin("1234", "1234");
    const { token } = await panelRepo.unlockParentPanel("1234");
    await panelRepo.setTrackUnlocked(token, student.id, "percent", true);

    render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-percent")).toHaveAttribute(
        "data-locked",
        "false",
      );
    });
    expect(screen.getByTestId("start-track-percent")).not.toBeDisabled();
  });

  it("PrintableWorksheetDoc renderiza folha de porcentagem (04 blank com fração empilhada sem '= ____' extra e 05 simbólica) com caixa Exemplo", () => {
    const sheet: PrintableWorksheet = {
      worksheet_id: "ws-pct-1",
      short_code: "F-0300",
      kind: "practice",
      student_name: "Helena",
      track: "percent",
      stage_id: "percent.04",
      created_at: "2026-12-07T02:00:00Z",
      question_count: 2,
      questions: [
        {
          position: 1,
          prompt: "1/4 = __%",
          answer_kind: "integer",
          layout: "blank",
        },
        {
          position: 2,
          prompt: "25% × 80",
          answer_kind: "integer",
          layout: "equation",
        },
      ],
    };

    render(PrintableWorksheetDoc, { props: { worksheets: [sheet] } });
    expect(screen.getByTestId("print-example-box")).toBeInTheDocument();
    const q1 = screen.getByTestId("print-q-1");
    expect(q1.querySelectorAll('[data-fraction-kind="fraction"]').length).toBe(
      1,
    );
    expect(q1.querySelector(".print-inline-blank")).not.toBeNull();
    expect(q1.textContent).toContain("%");
    expect(q1.querySelector(".print-answer-line")).toBeNull();

    const q2 = screen.getByTestId("print-q-2");
    expect(q2.textContent).toContain("25% × 80");
    expect(q2.querySelector(".print-answer-line")).not.toBeNull();
  });

  it("dicionário pt-BR da Fase 12 contém as 15 etapas, os 15 exemplos exatos, as 5 etiquetas e zero linguagem culpabilizante", () => {
    expect(ptBR.track.percent).toBe("Porcentagem");

    const pctStages = ptBR.stage.percent as Record<string, string>;
    expect(Object.keys(pctStages)).toHaveLength(15);
    for (let i = 1; i <= 15; i++) {
      const nn = String(i).padStart(2, "0");
      expect(pctStages[nn]).toBeTruthy();
      const exKey = `stage.percent.${nn}.example` as keyof typeof ptBR;
      expect(ptBR[exKey]).toBe(EXACT_PERCENT_EXAMPLES[nn]);
    }

    const newTags = [
      "percent_convert",
      "percent_of",
      "percent_rate",
      "percent_change",
      "percent_inverse",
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
