import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { setupI18n } from "$lib/i18n";
import { setProgressRepository, setStudentRepository } from "$lib/data";
import { resetMockBackendState } from "$lib/data/mock-backend";
import Page from "./+page.svelte";

setupI18n();

describe("Início Provisório — Modo Tela (Fase 3)", () => {
  beforeEach(() => {
    setStudentRepository(null);
    setProgressRepository(null);
    resetMockBackendState();
    window.sessionStorage.clear();
  });

  it("permite criar aluno e exibe as 4 trilhas com nomes de etapa em pt-BR", async () => {
    render(Page);

    await waitFor(() => {
      expect(
        screen.getByText("Nenhum aluno cadastrado ainda"),
      ).toBeInTheDocument();
    });

    const nameInput = screen.getByLabelText("Nome do novo aluno");
    await fireEvent.input(nameInput, { target: { value: "Lucas" } });
    await fireEvent.click(screen.getByRole("button", { name: "Criar aluno" }));

    await waitFor(() => {
      expect(screen.getByTestId("track-stage-addition")).toHaveTextContent(
        "Somas até 5",
      );
    });

    expect(screen.getByTestId("track-stage-subtraction")).toHaveTextContent(
      "Subtrações até 5",
    );
    expect(screen.getByTestId("track-stage-multiplication")).toHaveTextContent(
      "Tabuadas ×2, ×5 e ×10",
    );
    expect(screen.getByTestId("track-stage-division")).toHaveTextContent(
      "Tabuada inversa (divisão exata)",
    );
  });
});
