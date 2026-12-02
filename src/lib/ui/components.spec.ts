import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import NumericInput from "./NumericInput.svelte";
import ProgressBar from "./ProgressBar.svelte";
import StateView from "./StateView.svelte";

setupI18n();

describe("Componentes base do Design System (Fase 0)", () => {
  it("NumericInput filtra dígitos e confirma ao pressionar Enter", async () => {
    const onConfirm = vi.fn();
    render(NumericInput, {
      props: {
        id: "test-num",
        label: "Resposta",
        value: "",
        onConfirm,
      },
    });

    const input = screen.getByLabelText("Resposta") as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "4a2!" } });
    expect(input.value).toBe("42");

    await fireEvent.keyDown(input, { key: "Enter" });
    expect(onConfirm).toHaveBeenCalledWith("42");
  });

  it("ProgressBar expõe atributos ARIA acessíveis e valores corretos", () => {
    render(ProgressBar, {
      props: {
        value: 7,
        max: 20,
        label: "Progresso do bloco",
        summaryText: "7 de 20",
      },
    });

    const bar = screen.getByRole("progressbar", { name: "Progresso do bloco" });
    expect(bar).toHaveAttribute("aria-valuemin", "0");
    expect(bar).toHaveAttribute("aria-valuemax", "20");
    expect(bar).toHaveAttribute("aria-valuenow", "7");
    expect(screen.getByText("7 de 20")).toBeInTheDocument();
  });

  it("StateView renderiza estado de erro calmo com botão de ação", async () => {
    const onAction = vi.fn();
    render(StateView, {
      props: {
        kind: "error",
        title: "Aviso calmo",
        description: "Tente novamente em instantes.",
        actionLabel: "Recarregar",
        onAction,
      },
    });

    expect(screen.getByText("Aviso calmo")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Recarregar" }));
    expect(onAction).toHaveBeenCalledOnce();
  });
});
