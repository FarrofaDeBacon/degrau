import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import type { DailyPlan, Student } from "$lib/data";
import Dialog from "./Dialog.svelte";
import NumericInput from "./NumericInput.svelte";
import NumericKeypad from "./NumericKeypad.svelte";
import ProgressBar from "./ProgressBar.svelte";
import SessionCard from "./SessionCard.svelte";
import StateView from "./StateView.svelte";
import StudentSelectorBar from "./StudentSelectorBar.svelte";

setupI18n();

const SAMPLE_PLAN: DailyPlan = {
  local_day: 20790,
  planned_blocks: 3,
  completed_blocks: 1,
  session_completed: false,
  next_track: "subtraction",
  streak_days: 7,
  practiced_today: true,
  tracks: [
    {
      track: "addition",
      current_stage: "addition.02",
      has_progress: true,
      track_completed: false,
    },
    {
      track: "subtraction",
      current_stage: "subtraction.01",
      has_progress: true,
      track_completed: false,
    },
    {
      track: "multiplication",
      current_stage: "multiplication.01",
      has_progress: false,
      track_completed: false,
    },
    {
      track: "division",
      current_stage: "division.01",
      has_progress: false,
      track_completed: false,
    },
  ],
};

const SAMPLE_STUDENTS: Student[] = [
  {
    id: "st-1",
    name: "Lucas",
    birth_year: 2015,
    active: true,
    created_at: "2026-12-03T12:00:00Z",
    updated_at: "2026-12-03T12:00:00Z",
    deleted_at: null,
  },
  {
    id: "st-2",
    name: "Bia",
    birth_year: 2017,
    active: true,
    created_at: "2026-12-03T12:00:00Z",
    updated_at: "2026-12-03T12:00:00Z",
    deleted_at: null,
  },
];

describe("Componentes base do Design System (Fases 0, 3 e 4)", () => {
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

  it("SessionCard exibe bolinhas, marco de 7 dias, seletor 2/3 blocos e aciona próxima trilha", async () => {
    const onStartTrack = vi.fn();
    const onChangeDailyCount = vi.fn();

    render(SessionCard, {
      props: {
        plan: SAMPLE_PLAN,
        onStartTrack,
        onChangeDailyCount,
      },
    });

    expect(screen.getByTestId("session-progress-text")).toHaveTextContent(
      "1 de 3 blocos hoje",
    );
    expect(screen.getByTestId("session-streak-text")).toHaveTextContent(
      "7 dias seguidos",
    );
    expect(screen.getByTestId("streak-milestone-message")).toHaveTextContent(
      "7 dias seguidos! Uma semana inteira de constância.",
    );

    await fireEvent.click(screen.getByTestId("daily-count-2"));
    expect(onChangeDailyCount).toHaveBeenCalledWith(2);

    await fireEvent.click(screen.getByTestId("session-start-btn"));
    expect(onStartTrack).toHaveBeenCalledWith("subtraction");
  });

  it("SessionCard concluída exibe parabéns e botão secundário Mais um bloco", async () => {
    const onStartTrack = vi.fn();
    render(SessionCard, {
      props: {
        plan: {
          ...SAMPLE_PLAN,
          completed_blocks: 3,
          session_completed: true,
        },
        onStartTrack,
        onChangeDailyCount: vi.fn(),
      },
    });

    expect(screen.getByTestId("session-completed-panel")).toBeInTheDocument();
    await fireEvent.click(screen.getByTestId("session-one-more-btn"));
    expect(onStartTrack).toHaveBeenCalledWith("subtraction");
  });

  it("StudentSelectorBar troca aluno e aciona criar, editar e arquivar", async () => {
    const onSelectStudent = vi.fn();
    const onCreateClick = vi.fn();
    const onEditClick = vi.fn();
    const onArchiveClick = vi.fn();

    render(StudentSelectorBar, {
      props: {
        students: SAMPLE_STUDENTS,
        currentStudent: SAMPLE_STUDENTS[0],
        onSelectStudent,
        onCreateClick,
        onEditClick,
        onArchiveClick,
      },
    });

    await fireEvent.change(screen.getByTestId("student-select"), {
      target: { value: "st-2" },
    });
    expect(onSelectStudent).toHaveBeenCalledWith("st-2");

    await fireEvent.click(screen.getByTestId("new-student-btn"));
    await fireEvent.click(screen.getByTestId("edit-student-btn"));
    await fireEvent.click(screen.getByTestId("archive-student-btn"));
    expect(onCreateClick).toHaveBeenCalledOnce();
    expect(onEditClick).toHaveBeenCalledOnce();
    expect(onArchiveClick).toHaveBeenCalledOnce();
  });
});
