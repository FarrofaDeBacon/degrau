import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { setupI18n } from "$lib/i18n";
import {
  setDailyRepository,
  setProgressRepository,
  setStudentRepository,
  setWorksheetRepository,
} from "$lib/data";
import { resetMockBackendState } from "$lib/data/mock-backend";
import HomePage from "./+page.svelte";

setupI18n();

describe("Home da Fase 4 (Boas-vindas, Alunos, Sessão Diária, Treino Livre e Ponto de Partida)", () => {
  beforeEach(() => {
    setStudentRepository(null);
    setProgressRepository(null);
    setDailyRepository(null);
    setWorksheetRepository(null);
    resetMockBackendState();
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
});
