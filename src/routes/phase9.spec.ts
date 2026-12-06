import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import ptBR from "$lib/i18n/locales/pt-BR.json";
import "$lib/i18n";
import {
  getCatalogRepository,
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
import { panelSession } from "$lib/panel/session.svelte";
import PrintableWorksheetDoc from "$lib/ui/PrintableWorksheetDoc.svelte";
import StageIntroCard from "$lib/ui/StageIntroCard.svelte";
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

describe("Fase 9 — Catálogo dinâmico, pré-requisitos, StageIntroCard, layout blank e folha A4", () => {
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

  it("Home renderiza dinamicamente as 5 trilhas do catálogo com factors bloqueada e desbloqueável pelo painel", async () => {
    const studentRepo = getStudentRepository();
    const student = await studentRepo.createStudent({ name: "Lucas" });
    await studentRepo.setCurrentStudent(student.id);

    const { unmount } = render(HomePage);

    await waitFor(() => {
      expect(screen.getByTestId("track-card-addition")).toBeInTheDocument();
      expect(screen.getByTestId("track-card-factors")).toBeInTheDocument();
    });

    expect(screen.getByTestId("track-card-factors")).toHaveAttribute(
      "data-locked",
      "true",
    );
    expect(screen.getByTestId("track-locked-badge-factors")).toHaveTextContent(
      "Bloqueada",
    );
    expect(screen.getByTestId("start-track-factors")).toBeDisabled();
    expect(screen.getByTestId("placement-action-factors")).toBeDisabled();
    expect(screen.getByTestId("placement-paper-factors")).toBeDisabled();
    unmount();

    // Responsável libera a trilha no Painel dos Pais
    const panelRepo = getPanelRepository();
    await panelRepo.setupParentPin("1234", "1234");
    const { token } = await panelRepo.unlockParentPanel("1234");
    await panelRepo.setTrackUnlocked(token, student.id, "factors", true);

    render(HomePage);
    await waitFor(() => {
      expect(screen.getByTestId("track-card-factors")).toHaveAttribute(
        "data-locked",
        "false",
      );
    });
    expect(screen.getByTestId("start-track-factors")).not.toBeDisabled();
  });

  it("StageIntroCard exibe exemplo resolvido e aciona onContinue ao clicar em Entendi, começar", async () => {
    const onContinue = vi.fn();
    render(StageIntroCard, {
      props: {
        track: "factors",
        stageId: "factors.01",
        exampleText: ptBR["stage.factors.01.example"],
        onContinue,
      },
    });

    expect(screen.getByTestId("stage-intro-card")).toBeInTheDocument();
    expect(screen.getByTestId("stage-intro-example")).toHaveTextContent(
      "6, 12, 18, __ → 24",
    );
    await fireEvent.click(screen.getByTestId("stage-intro-continue-btn"));
    expect(onContinue).toHaveBeenCalledTimes(1);
  });

  it("PrintableWorksheetDoc renderiza caixa Exemplo em factors.01, omite '= ____' no layout blank e oculta Exemplo em etapas antigas e nivelamento", () => {
    const factorsSheet: PrintableWorksheet = {
      worksheet_id: "ws-f1",
      short_code: "F-0001",
      kind: "practice",
      student_name: "Lucas",
      track: "factors",
      stage_id: "factors.01",
      created_at: "2026-12-05T12:00:00Z",
      question_count: 2,
      questions: [
        {
          position: 1,
          prompt: "6, 12, 18, __",
          answer_kind: "integer",
          layout: "blank",
        },
        {
          position: 2,
          prompt: "MMC(3, 6)",
          answer_kind: "integer",
          layout: "equation",
        },
      ],
    };

    const { unmount } = render(PrintableWorksheetDoc, {
      props: { worksheets: [factorsSheet] },
    });

    expect(screen.getByTestId("print-example-box")).toHaveTextContent(
      ptBR["stage.factors.01.example"],
    );
    const q1 = screen.getByTestId("print-q-1");
    expect(q1.textContent).not.toContain("=");
    expect(q1.querySelector(".print-inline-blank")).not.toBeNull();

    const q2 = screen.getByTestId("print-q-2");
    expect(q2.textContent).toContain("MMC(3, 6)");
    expect(q2.textContent).toContain("=");
    unmount();

    // Etapa antiga (addition.01) não exibe caixa de exemplo
    const additionSheet: PrintableWorksheet = {
      ...factorsSheet,
      worksheet_id: "ws-a1",
      short_code: "F-0002",
      track: "addition",
      stage_id: "addition.01",
      questions: [
        {
          position: 1,
          prompt: "2 + 3",
          answer_kind: "integer",
          layout: "equation",
        },
      ],
    };
    const { unmount: unmountAdd } = render(PrintableWorksheetDoc, {
      props: { worksheets: [additionSheet] },
    });
    expect(screen.queryByTestId("print-example-box")).toBeNull();
    unmountAdd();

    // Folha de nivelamento de factors não exibe caixa de exemplo
    const placementSheet: PrintableWorksheet = {
      ...factorsSheet,
      worksheet_id: "ws-p1",
      short_code: "F-0003",
      kind: "placement",
      stage_id: null,
    };
    render(PrintableWorksheetDoc, {
      props: { worksheets: [placementSheet] },
    });
    expect(screen.queryByTestId("print-example-box")).toBeNull();
  });

  it("dicionário pt-BR da Fase 9 contém as 8 etapas de factors, os 8 exemplos e zero linguagem culpabilizante", () => {
    const factorsStages = ptBR.stage.factors as Record<string, string>;
    expect(Object.keys(factorsStages)).toHaveLength(8);
    for (let i = 1; i <= 8; i++) {
      const nn = String(i).padStart(2, "0");
      expect(factorsStages[nn]).toBeTruthy();
      const exKey = `stage.factors.${nn}.example` as keyof typeof ptBR;
      expect(typeof ptBR[exKey]).toBe("string");
      expect((ptBR[exKey] as string).length).toBeGreaterThan(10);
    }

    const fullLower = JSON.stringify(ptBR).toLowerCase();
    for (const word of FORBIDDEN_BLAME_WORDS) {
      expect(fullLower).not.toContain(word);
    }

    expect(getCatalogRepository()).toBeDefined();
  });
});
