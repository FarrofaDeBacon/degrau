import { render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { setupI18n } from "$lib/i18n";
import { setSystemRepository } from "$lib/data";
import { resetMockSystemState } from "$lib/data/mock-system-repository";
import Page from "./+page.svelte";

setupI18n();

describe("App Shell — Página Inicial da Fase 0", () => {
  beforeEach(() => {
    setSystemRepository(null);
    resetMockSystemState();
  });

  it("carrega status via SystemRepository e exibe interface em pt-BR", async () => {
    render(Page);

    expect(
      screen.getByRole("heading", {
        name: "Base pronta para construir os degraus",
      }),
    ).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByTestId("db-status")).toHaveTextContent("Pronto");
    });

    expect(
      screen.getByLabelText("Resposta numérica de exemplo"),
    ).toBeInTheDocument();
  });
});
