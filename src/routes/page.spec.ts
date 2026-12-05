import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { setupI18n } from "$lib/i18n";
import {
  getBackupRepository,
  setBackupRepository,
  setDailyRepository,
  setProgressRepository,
  setStudentRepository,
  setWorksheetRepository,
} from "$lib/data";
import { resetMockBackendState } from "$lib/data/mock-backend";
import {
  configureMockBackupState,
  resetMockBackupState,
} from "$lib/data/mock-backup-repository";
import HomePage from "./+page.svelte";

setupI18n();

describe("Home da Fase 4 (Boas-vindas, Alunos, Sessão Diária, Treino Livre e Ponto de Partida)", () => {
  beforeEach(() => {
    setStudentRepository(null);
    setProgressRepository(null);
    setDailyRepository(null);
    setWorksheetRepository(null);
    setBackupRepository(null);
    resetMockBackendState();
    resetMockBackupState();
  });

  it("mostra boas-vindas sem alunos, permite criar aluno e exibe convite ao nivelamento e Sessão de hoje", async () => {
    render(HomePage);

    await waitFor(() => {
      expect(screen.getByTestId("welcome-empty-view")).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByTestId("welcome-create-student-btn"));
    const nameInput = screen.getByLabelText("Nome do aluno");
    await fireEvent.input(nameInput, { target: { value: "Lucas" } });
    await fireEvent.click(screen.getByTestId("confirm-create-student-btn"));

    await waitFor(() => {
      expect(screen.getByTestId("student-selector-bar")).toBeInTheDocument();
      expect(screen.getByTestId("placement-invite-card")).toBeInTheDocument();
      expect(screen.getByTestId("daily-session-card")).toBeInTheDocument();
      expect(screen.getByTestId("home-worksheets-card")).toBeInTheDocument();
      expect(screen.getByTestId("track-card-addition")).toBeInTheDocument();
      expect(screen.getByTestId("placement-action-addition")).toHaveTextContent(
        "Descobrir",
      );
      expect(screen.getByTestId("placement-paper-addition")).toHaveTextContent(
        "No papel",
      );
    });
  });

  it("exibe cartão discreto de lembrete de backup quando devido e aviso pós-restauração uma única vez", async () => {
    configureMockBackupState({
      reminderDue: true,
      daysSinceBackup: 15,
      pendingNotice: { outcome: "applied" },
    });

    const studentRepo = (await import("$lib/data")).getStudentRepository();
    const s = await studentRepo.createStudent({ name: "Helena" });
    await studentRepo.setCurrentStudent(s.id);

    render(HomePage);

    await waitFor(() => {
      expect(screen.getByTestId("backup-reminder-card")).toBeInTheDocument();
      expect(screen.getByTestId("backup-reminder-card")).toHaveTextContent(
        "15 dias",
      );
      expect(screen.getByRole("dialog")).toHaveTextContent(
        "Backup restaurado com sucesso",
      );
    });

    // Confirma que ackRestoreNotice foi chamado automaticamente e limpou o aviso
    const statusAfter = await getBackupRepository().getBackupStatus(-180);
    expect(statusAfter.restore_outcome_pending_notice).toBeNull();

    await fireEvent.click(screen.getByTestId("restore-notice-ack-btn"));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
  });
});
