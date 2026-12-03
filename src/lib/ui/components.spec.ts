import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import Dialog from "./Dialog.svelte";
import NumericInput from "./NumericInput.svelte";
import NumericKeypad from "./NumericKeypad.svelte";
import ProgressBar from "./ProgressBar.svelte";
import StateView from "./StateView.svelte";

setupI18n();

describe("Componentes base do Design System (Fases 0 e 3)", () => {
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

  it("NumericInput aceita formato com 'r' quando allowRemainder está ativo", async () => {
    const onConfirm = vi.fn();
    render(NumericInput, {
      props: {
        id: "test-rem",
        label: "Divisão com resto",
        value: "",
        allowRemainder: true,
        onConfirm,
      },
    });

    const input = screen.getByLabelText(
      "Divisão com resto",
    ) as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "5 r 2x!" } });
    expect(input.value).toBe("5 r 2");

    await fireEvent.keyDown(input, { key: "Enter" });
    expect(onConfirm).toHaveBeenCalledWith("5 r 2");
  });

  it("NumericKeypad aciona dígitos, tecla 'r', apagar e confirmar", async () => {
    const onDigit = vi.fn();
    const onRemainder = vi.fn();
    const onBackspace = vi.fn();
    const onConfirm = vi.fn();

    render(NumericKeypad, {
      props: {
        allowRemainder: true,
        onDigit,
        onRemainder,
        onBackspace,
        onConfirm,
      },
    });

    await fireEvent.click(screen.getByRole("button", { name: "Número 5" }));
    await fireEvent.click(screen.getByTestId("keypad-remainder"));
    await fireEvent.click(screen.getByRole("button", { name: "Número 2" }));
    await fireEvent.click(screen.getByTestId("keypad-backspace"));
    await fireEvent.click(screen.getByTestId("keypad-confirm"));

    expect(onDigit).toHaveBeenNthCalledWith(1, "5");
    expect(onDigit).toHaveBeenNthCalledWith(2, "2");
    expect(onRemainder).toHaveBeenCalledOnce();
    expect(onBackspace).toHaveBeenCalledOnce();
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  it("Dialog fecha ao pressionar Escape", async () => {
    const onClose = vi.fn();
    render(Dialog, {
      props: {
        open: true,
        title: "Sair do bloco?",
        description: "O progresso deste bloco não será salvo.",
        onClose,
      },
    });

    expect(
      screen.getByRole("dialog", { name: "Sair do bloco?" }),
    ).toBeInTheDocument();
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("ProgressBar expõe atributos ARIA acessíveis e valores corretos", () => {
    render(ProgressBar, {
      props: {
        value: 7,
        max: 20,
        label: "Progresso do bloco",
        summaryText: "7/20",
      },
    });

    const bar = screen.getByRole("progressbar", { name: "Progresso do bloco" });
    expect(bar).toHaveAttribute("aria-valuemin", "0");
    expect(bar).toHaveAttribute("aria-valuemax", "20");
    expect(bar).toHaveAttribute("aria-valuenow", "7");
    expect(screen.getByText("7/20")).toBeInTheDocument();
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
