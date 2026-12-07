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
  formatFractionAriaLabel,
  hasFractionTokens,
  hasPowerOrRootTokens,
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

const POWER_AND_ROOT_CASES: Array<{
  prompt: string;
  supCount: number;
  expectedAria: string;
}> = [
  { prompt: "6^2", supCount: 1, expectedAria: "6 ao quadrado" },
  { prompt: "10^2", supCount: 1, expectedAria: "10 ao quadrado" },
  { prompt: "14^2", supCount: 1, expectedAria: "14 ao quadrado" },
  { prompt: "25^2", supCount: 1, expectedAria: "25 ao quadrado" },
  { prompt: "30^2", supCount: 1, expectedAria: "30 ao quadrado" },
  { prompt: "4^3", supCount: 1, expectedAria: "4 ao cubo" },
  { prompt: "10^3", supCount: 1, expectedAria: "10 ao cubo" },
  { prompt: "2^5", supCount: 1, expectedAria: "2 elevado a 5" },
  { prompt: "2^10", supCount: 1, expectedAria: "2 elevado a 10" },
  { prompt: "10^4", supCount: 1, expectedAria: "10 elevado a 4" },
  { prompt: "10^6", supCount: 1, expectedAria: "10 elevado a 6" },
  { prompt: "3^4", supCount: 1, expectedAria: "3 elevado a 4" },
  { prompt: "4^6", supCount: 1, expectedAria: "4 elevado a 6" },
  { prompt: "7^1", supCount: 1, expectedAria: "7 elevado a 1" },
  { prompt: "7^0", supCount: 1, expectedAria: "7 elevado a 0" },
  { prompt: "√49", supCount: 0, expectedAria: "raiz quadrada de 49" },
  { prompt: "√100", supCount: 0, expectedAria: "raiz quadrada de 100" },
  { prompt: "√196", supCount: 0, expectedAria: "raiz quadrada de 196" },
  { prompt: "√900", supCount: 0, expectedAria: "raiz quadrada de 900" },
  { prompt: "5 + 3^2", supCount: 1, expectedAria: "5 mais 3 ao quadrado" },
  { prompt: "20 − 2^4", supCount: 1, expectedAria: "20 menos 2 elevado a 4" },
  { prompt: "4 × 3^3", supCount: 1, expectedAria: "4 vezes 3 ao cubo" },
  {
    prompt: "3^2 + 4^3",
    supCount: 2,
    expectedAria: "3 ao quadrado mais 4 ao cubo",
  },
  {
    prompt: "√16 + √9",
    supCount: 0,
    expectedAria: "raiz quadrada de 16 mais raiz quadrada de 9",
  },
  {
    prompt: "√81 − √25",
    supCount: 0,
    expectedAria: "raiz quadrada de 81 menos raiz quadrada de 25",
  },
  {
    prompt: "3 × √36",
    supCount: 0,
    expectedAria: "3 vezes raiz quadrada de 36",
  },
  {
    prompt: "√(3^2 + 4^2)",
    supCount: 2,
    expectedAria: "raiz quadrada de 3 ao quadrado mais 4 ao quadrado",
  },
  {
    prompt: "√(13^2 − 5^2)",
    supCount: 2,
    expectedAria: "raiz quadrada de 13 ao quadrado menos 5 ao quadrado",
  },
];

const EXACT_POWERS_EXAMPLES: Record<string, string> = {
  "01": "Elevar ao quadrado é multiplicar o número por ele mesmo. Exemplo: 6^2 = 6 × 6 = 36.",
  "02": "Mesmo cálculo com números maiores. Exemplo: 14^2 = 14 × 14 = 196.",
  "03": "Elevar ao cubo é multiplicar três vezes. Exemplo: 4^3 = 4 × 4 × 4 = 64.",
  "04": "Nas potências de 2, cada passo dobra. Exemplo: 2^5 = 2 × 2 × 2 × 2 × 2 = 32.",
  "05": "Potência de 10: o resultado tem tantos zeros quanto o expoente. Exemplo: 10^4 = 10000.",
  "06": "O expoente diz quantas vezes o número se multiplica. Exemplo: 3^4 = 3 × 3 × 3 × 3 = 81.",
  "07": "Número elevado a 1 é ele mesmo; elevado a 0 dá 1. Exemplo: 7^1 = 7 e 7^0 = 1.",
  "08": "Raiz quadrada é o contrário do quadrado: qual número vezes ele mesmo dá esse? Exemplo: √49 = 7, porque 7 × 7 = 49.",
  "09": "Mesmo cálculo com números maiores. Exemplo: √196 = 14, porque 14 × 14 = 196.",
  "10": "Resolva primeiro as potências, depois some, subtraia ou multiplique. Exemplo: 5 + 3^2 = 5 + 9 = 14.",
  "11": "Resolva as raízes primeiro. Exemplo: √16 + √9 = 4 + 3 = 7.",
  "12": "Faça a conta dentro da raiz e depois ache a raiz. Exemplo: √(3^2 + 4^2) = √25 = 5.",
};

describe("Fase 13 — Potências e Raízes: FractionText (<sup>, √, aria-label), catálogo 9 trilhas, i18n e folha A4", () => {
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

  it("renderiza >= 25 prompts reais de potências e raízes com <sup>, glifo √, aria-label legível e sem regressão em frações/decimais/porcentagem", () => {
    expect(POWER_AND_ROOT_CASES.length).toBeGreaterThanOrEqual(25);

    for (const { prompt, supCount, expectedAria } of POWER_AND_ROOT_CASES) {
      const tokens = parseFractionTokens(prompt);
      expect(hasPowerOrRootTokens(tokens), `prompt="${prompt}"`).toBe(true);
      expect(formatFractionAriaLabel(tokens)).toBe(expectedAria);

      const { container, unmount } = render(FractionText, {
        props: { text: prompt },
      });
      const sups = container.querySelectorAll("sup.math-exp");
      expect(sups.length, `supCount em "${prompt}"`).toBe(supCount);
      expect(container.textContent).not.toContain("^");
      if (prompt.includes("√")) {
        expect(container.textContent).toContain("√");
      }
      const rootSpan = container.querySelector("[aria-label]");
      expect(rootSpan?.getAttribute("aria-label")).toBe(expectedAria);
      unmount();
    }

    // Sem regressão em frações, decimais e porcentagem
    expect(hasFractionTokens(parseFractionTokens("2/3 + 1/4"))).toBe(true);
    expect(hasPowerOrRootTokens(parseFractionTokens("0,8 + 0,5"))).toBe(false);
    expect(hasPowerOrRootTokens(parseFractionTokens("80 + 25%"))).toBe(false);
    expect(hasFractionTokens(parseFractionTokens("1/4 = __%"))).toBe(true);
  });

  it("Home exibe 9 trilhas com Potências e raízes bloqueada por pré-requisitos e liberável pelo painel", async () => {
    const studentRepo = getStudentRepository();
    const student = await studentRepo.createStudent({ name: "Clara" });
    await studentRepo.setCurrentStudent(student.id);

    const { unmount } = render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-powers")).toBeInTheDocument();
    });
    expect(screen.getByTestId("track-card-powers")).toHaveAttribute(
      "data-locked",
      "true",
    );
    expect(screen.getByTestId("start-track-powers")).toBeDisabled();
    unmount();

    const panelRepo = getPanelRepository();
    await panelRepo.setupParentPin("1234", "1234");
    const { token } = await panelRepo.unlockParentPanel("1234");
    await panelRepo.setTrackUnlocked(token, student.id, "powers", true);

    render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-powers")).toHaveAttribute(
        "data-locked",
        "false",
      );
    });
    expect(screen.getByTestId("start-track-powers")).not.toBeDisabled();
  });

  it("PrintableWorksheetDoc renderiza folha de potências/raízes com <sup>, √ e caixa Exemplo", () => {
    const sheet: PrintableWorksheet = {
      worksheet_id: "ws-pow-1",
      short_code: "F-0400",
      kind: "practice",
      student_name: "Clara",
      track: "powers",
      stage_id: "powers.12",
      created_at: "2026-12-07T07:00:00Z",
      question_count: 2,
      questions: [
        {
          position: 1,
          prompt: "√(3^2 + 4^2)",
          answer_kind: "integer",
          layout: "equation",
        },
        {
          position: 2,
          prompt: "10^6",
          answer_kind: "integer",
          layout: "equation",
        },
      ],
    };

    render(PrintableWorksheetDoc, { props: { worksheets: [sheet] } });
    const exBox = screen.getByTestId("print-example-box");
    expect(exBox.querySelectorAll("sup.math-exp").length).toBe(2);
    expect(exBox.textContent).toContain("√");

    const q1 = screen.getByTestId("print-q-1");
    expect(q1.querySelectorAll("sup.math-exp").length).toBe(2);
    expect(q1.textContent).toContain("√");
    expect(q1.textContent).not.toContain("^");

    const q2 = screen.getByTestId("print-q-2");
    expect(q2.querySelectorAll("sup.math-exp").length).toBe(1);
    expect(q2.textContent).not.toContain("^");
  });

  it("dicionário pt-BR da Fase 13 contém as 12 etapas, os 12 exemplos exatos, as 4 etiquetas e zero linguagem culpabilizante", () => {
    expect(ptBR.track.powers).toBe("Potências e raízes");

    const pwStages = ptBR.stage.powers as Record<string, string>;
    expect(Object.keys(pwStages)).toHaveLength(12);
    for (let i = 1; i <= 12; i++) {
      const nn = String(i).padStart(2, "0");
      expect(pwStages[nn]).toBeTruthy();
      const exKey = `stage.powers.${nn}.example` as keyof typeof ptBR;
      expect(ptBR[exKey]).toBe(EXACT_POWERS_EXAMPLES[nn]);
    }

    const newTags = ["power", "root", "order_ops", "pythagoras"];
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
