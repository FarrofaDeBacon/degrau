import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { setupI18n } from "$lib/i18n";
import ptBR from "$lib/i18n/locales/pt-BR.json";
import {
  setPanelRepository,
  setReportRepository,
  type CommonErrorsReport,
  type DailyActivityDay,
  type PanelStudent,
  type StreakSummary,
  type StudentOverviewReport,
} from "$lib/data";
import {
  advanceMockPanelClockSeconds,
  configureMockPanelState,
  getLastMockRecoveryCode,
  resetMockPanelState,
} from "$lib/data/mock-panel-repository";
import { panelSession } from "$lib/panel/session.svelte";
import PrintableReportDoc from "$lib/ui/PrintableReportDoc.svelte";
import PanelPage from "./+page.svelte";

setupI18n();

function collectStrings(obj: unknown, acc: string[] = []): string[] {
  if (typeof obj === "string") {
    acc.push(obj);
  } else if (Array.isArray(obj)) {
    for (const item of obj) collectStrings(item, acc);
  } else if (obj && typeof obj === "object") {
    for (const val of Object.values(obj)) collectStrings(val, acc);
  }
  return acc;
}

describe("Painel dos Pais (/panel — Fase 7)", () => {
  beforeEach(() => {
    setPanelRepository(null);
    setReportRepository(null);
    resetMockPanelState();
    panelSession.resetAll();
  });

  it("não usa nenhuma palavra culpabilizante nas chaves i18n de panel, report e errorTags", () => {
    const forbidden = ["falha", "fraco", "ruim", "erro grave", "reprovado"];
    const texts = [
      ...collectStrings(ptBR.panel),
      ...collectStrings(ptBR.report),
      ...collectStrings(ptBR.errorTags),
    ];
    for (const text of texts) {
      const lower = text.toLowerCase();
      for (const bad of forbidden) {
        expect(
          lower,
          `Texto "${text}" contém termo proibido "${bad}"`,
        ).not.toContain(bad);
      }
    }
  });

  it("cria PIN, mostra código de recuperação uma vez com checkbox obrigatório e entra no dashboard com tabela acessível", async () => {
    render(PanelPage);

    await waitFor(() => {
      expect(screen.getByTestId("pin-setup-form")).toBeInTheDocument();
    });

    await fireEvent.input(screen.getByTestId("setup-pin-input"), {
      target: { value: "2468" },
    });
    await fireEvent.input(screen.getByTestId("setup-pin-confirm-input"), {
      target: { value: "2468" },
    });
    await fireEvent.submit(screen.getByTestId("pin-setup-form"));

    await waitFor(() => {
      expect(screen.getByTestId("recovery-once-card")).toBeInTheDocument();
    });

    const code = screen.getByTestId("recovery-code-value").textContent?.trim();
    expect(code).toMatch(/^[A-Z0-9]{4}-[A-Z0-9]{4}-[A-Z0-9]{4}$/);
    expect(screen.getByTestId("recovery-continue-btn")).toBeDisabled();

    await fireEvent.click(screen.getByTestId("recovery-saved-checkbox"));
    expect(screen.getByTestId("recovery-continue-btn")).not.toBeDisabled();
    await fireEvent.click(screen.getByTestId("recovery-continue-btn"));

    await waitFor(() => {
      expect(screen.getByTestId("panel-dashboard")).toBeInTheDocument();
      expect(
        screen.getByTestId("panel-track-card-addition"),
      ).toBeInTheDocument();
      expect(screen.getByTestId("activity-bar-chart")).toBeInTheDocument();
      expect(screen.getByTestId("panel-attention-section")).toBeInTheDocument();
      expect(screen.getByTestId("panel-history-table")).toBeInTheDocument();
    });

    // Alternativa acessível em tabela para o gráfico
    await fireEvent.click(screen.getByTestId("toggle-activity-table-btn"));
    await waitFor(() => {
      expect(
        screen.getByTestId("activity-accessible-table"),
      ).toBeInTheDocument();
    });

    // Seletor de Ritmo de tempo (100% -> 150%)
    expect(screen.getByTestId("panel-pace-100")).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await fireEvent.click(screen.getByTestId("panel-pace-150"));
    await waitFor(() => {
      expect(screen.getByTestId("panel-pace-150")).toHaveAttribute(
        "aria-pressed",
        "true",
      );
    });
  });

  it("exibe erro calmo em PIN errado, bloqueio regressivo na 5ª tentativa e permite redefinir via Esqueci o PIN", async () => {
    configureMockPanelState({
      pinConfigured: true,
      pin: "1357",
      recoveryCode: "A7K3-M9P2-X4Q8",
    });

    render(PanelPage);

    await waitFor(() => {
      expect(screen.getByTestId("pin-unlock-gate")).toBeInTheDocument();
    });

    // 4 tentativas erradas => erro calmo
    for (let attempt = 1; attempt <= 4; attempt += 1) {
      await fireEvent.keyDown(window, { key: "9" });
      await fireEvent.keyDown(window, { key: "9" });
      await fireEvent.keyDown(window, { key: "9" });
      await fireEvent.keyDown(window, { key: "9" });
      await fireEvent.click(screen.getByTestId("keypad-confirm"));
      await waitFor(() => {
        expect(screen.getByTestId("gate-error-alert")).toHaveTextContent(
          "PIN incorreto. Tente de novo.",
        );
      });
    }

    // 5ª tentativa errada => bloqueio de 01:00
    await fireEvent.keyDown(window, { key: "9" });
    await fireEvent.keyDown(window, { key: "9" });
    await fireEvent.keyDown(window, { key: "9" });
    await fireEvent.keyDown(window, { key: "9" });
    await fireEvent.click(screen.getByTestId("keypad-confirm"));

    await waitFor(() => {
      expect(screen.getByTestId("pin-locked-countdown")).toHaveTextContent(
        "01:00",
      );
    });

    // Avança relógio simulado além de 60s e usa Esqueci o PIN
    advanceMockPanelClockSeconds(65);
    await fireEvent.click(screen.getByTestId("forgot-pin-btn"));
    await fireEvent.click(screen.getByTestId("reset-back-btn"));

    await waitFor(() => {
      expect(
        screen.queryByTestId("pin-locked-countdown"),
      ).not.toBeInTheDocument();
    });

    await fireEvent.click(screen.getByTestId("forgot-pin-btn"));
    await waitFor(() => {
      expect(screen.getByTestId("pin-reset-form")).toBeInTheDocument();
    });

    const lastCode = getLastMockRecoveryCode();
    expect(lastCode).toBe("A7K3-M9P2-X4Q8");
    await fireEvent.input(screen.getByTestId("reset-recovery-input"), {
      target: { value: lastCode! },
    });
    await fireEvent.input(screen.getByTestId("reset-new-pin-input"), {
      target: { value: "5678" },
    });
    await fireEvent.input(screen.getByTestId("reset-new-pin-confirm-input"), {
      target: { value: "5678" },
    });
    await fireEvent.submit(screen.getByTestId("pin-reset-form"));

    await waitFor(() => {
      expect(screen.getByTestId("recovery-once-card")).toBeInTheDocument();
    });
    const newCode = screen
      .getByTestId("recovery-code-value")
      .textContent?.trim();
    expect(newCode).not.toBe(lastCode);
    await fireEvent.click(screen.getByTestId("recovery-saved-checkbox"));
    await fireEvent.click(screen.getByTestId("recovery-continue-btn"));

    await waitFor(() => {
      expect(screen.getByTestId("panel-dashboard")).toBeInTheDocument();
    });
  });

  it("bloqueia automaticamente ao expirar sessão no backend preservando aluno e período", async () => {
    configureMockPanelState({
      pinConfigured: true,
      pin: "4321",
      recoveryCode: "A7K3-M9P2-X4Q8",
    });

    render(PanelPage);

    await waitFor(() => {
      expect(screen.getByTestId("pin-unlock-gate")).toBeInTheDocument();
    });

    for (const d of ["4", "3", "2", "1"]) {
      await fireEvent.keyDown(window, { key: d });
    }
    await fireEvent.click(screen.getByTestId("keypad-confirm"));

    await waitFor(() => {
      expect(screen.getByTestId("panel-dashboard")).toBeInTheDocument();
    });

    // Seleciona período de 90 dias
    await fireEvent.click(screen.getByTestId("panel-range-90"));
    await waitFor(() => {
      expect(panelSession.selectedRangeDays).toBe(90);
    });
    const rememberedStudent = panelSession.selectedStudentId;
    expect(rememberedStudent).toBeTruthy();

    // Avança 601s no relógio do mock backend e dispara nova leitura -> deve voltar ao gate preservando seleções
    advanceMockPanelClockSeconds(601);
    await fireEvent.click(screen.getByTestId("panel-range-7"));

    await waitFor(() => {
      expect(screen.getByTestId("pin-unlock-gate")).toBeInTheDocument();
      expect(screen.getByTestId("session-expired-notice")).toBeInTheDocument();
    });

    expect(panelSession.selectedStudentId).toBe(rememberedStudent);
  });

  it("renderiza PrintableReportDoc com dados do aluno, trilhas, atividade e pontos de atenção", () => {
    const student: PanelStudent = {
      id: "st-1",
      name: "Ana",
      birth_year: 2017,
      archived: false,
    };
    const overview: StudentOverviewReport = {
      student_id: "st-1",
      range_days: 30,
      tracks: [
        {
          track: "addition",
          current_stage: "addition.04",
          stage_index: 4,
          total_stages: 9,
          track_completed: false,
          blocks_in_range: 4,
          accuracy_percent: 92,
          advance_count: 2,
          repeat_count: 2,
          regress_count: 0,
          last_activity_day: 20261204,
        },
      ],
    };
    const dailyActivity: DailyActivityDay[] = [
      {
        local_day: 20261204,
        blocks_count: 2,
        questions_count: 40,
        correct_count: 37,
        total_seconds: 300,
        screen_blocks: 1,
        paper_blocks: 1,
      },
    ];
    const streaks: StreakSummary = {
      current_streak_days: 3,
      longest_streak_days: 6,
    };
    const commonErrors: CommonErrorsReport = {
      total_errors: 5,
      top_tags: [{ tag: "carry", count: 3, percent_of_errors: 60 }],
      top_missed_prompts: [{ prompt: "7 × 8", wrong_count: 4, total_count: 6 }],
    };

    render(PrintableReportDoc, {
      props: {
        student,
        pacePercent: 125,
        rangeDays: 30,
        generatedDate: "04/12/2026",
        appVersion: "0.9.0",
        overview,
        dailyActivity,
        streaks,
        commonErrors,
      },
    });

    const doc = screen.getByTestId("printable-report-doc");
    expect(doc).toHaveTextContent("Ana");
    expect(doc).toHaveTextContent("Ritmo: 125%");
    expect(doc).toHaveTextContent("0.9.0");
    expect(doc).toHaveTextContent("92%");
    expect(doc).toHaveTextContent("Vai um na soma");
    expect(doc).toHaveTextContent("7 × 8");
  });
});
