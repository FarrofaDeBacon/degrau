import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import type {
  AnswerKey,
  DailyPlan,
  PrintableWorksheet,
  Student,
} from "$lib/data";
import AnswerKeyDoc from "./AnswerKeyDoc.svelte";
import Dialog from "./Dialog.svelte";
import NumericInput from "./NumericInput.svelte";
import NumericKeypad from "./NumericKeypad.svelte";
import PrintableWorksheetDoc from "./PrintableWorksheetDoc.svelte";
import ProgressBar from "./ProgressBar.svelte";
import SessionCard from "./SessionCard.svelte";
import StateView from "./StateView.svelte";
import StudentSelectorBar from "./StudentSelectorBar.svelte";
import WorksheetGradeForm from "./WorksheetGradeForm.svelte";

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

  it("PrintableWorksheetDoc renderiza 20 questões em 2 páginas A5 (10 + 10), cabeçalho completo na p.1, compacto na p.2, resto '= ____ r ____' e zero respostas no DOM", () => {
    const sampleSheet: PrintableWorksheet = {
      worksheet_id: "ws-1",
      short_code: "F-0042",
      kind: "practice",
      student_name: "Lucas",
      track: "division",
      stage_id: "division.03",
      created_at: "2026-12-03T12:00:00Z",
      question_count: 20,
      target_minutes: 7,
      questions: Array.from({ length: 20 }, (_, i) => ({
        position: i + 1,
        prompt: `${17 + i} \u00F7 3`,
        answer_kind: "quotient_remainder" as const,
      })),
    };

    const { container } = render(PrintableWorksheetDoc, {
      props: { worksheets: [sampleSheet] },
    });

    const pages = screen.getAllByTestId("print-page");
    expect(pages.length).toBe(2);
    expect(screen.getByTestId("print-short-code")).toHaveTextContent("F-0042");
    expect(screen.getByTestId("print-header")).toHaveTextContent("Degrau");
    expect(screen.getByTestId("print-header")).toHaveTextContent("Lucas");
    expect(screen.getByTestId("print-stage-name")).toHaveTextContent(
      "Divisão com resto por 1 dígito",
    );
    expect(screen.getByTestId("print-time-fields")).toHaveTextContent(
      "Início __:__",
    );
    expect(screen.getByTestId("print-target-time")).toHaveTextContent(
      "Tempo-alvo: 7 min",
    );
    expect(screen.getByTestId("print-score-box")).toHaveTextContent(
      "Acertos ___ / 20",
    );
    expect(screen.getByTestId("print-header-compact")).toHaveTextContent(
      "Lucas • F-0042 • página 2/2",
    );

    const grids = screen.getAllByTestId("print-questions-grid");
    expect(grids.length).toBe(2);
    expect(grids[0].querySelectorAll(".print-question").length).toBe(10);
    expect(grids[1].querySelectorAll(".print-question").length).toBe(10);
    expect(container.textContent).toContain("= ____ r ____");
    // Nenhuma resposta real (ex.: "5 r 2") aparece no DOM da folha do aluno
    expect(container.textContent).not.toContain("5 r 2");
  });

  it("PrintableWorksheetDoc pagina folha de nivelamento de 36 questões em 4 páginas A5 equilibradas (9 cada) com cabeçalho completo na p.1, compacto nas demais e sem nomes de etapa", () => {
    const placementSheet: PrintableWorksheet = {
      worksheet_id: "ws-pl",
      short_code: "F-0043",
      kind: "placement",
      student_name: "Bia",
      track: "addition",
      stage_id: null,
      created_at: "2026-12-03T12:00:00Z",
      question_count: 36,
      questions: Array.from({ length: 36 }, (_, i) => ({
        position: i + 1,
        prompt: `${i + 1} + 2`,
        answer_kind: "integer" as const,
      })),
    };

    render(PrintableWorksheetDoc, {
      props: { worksheets: [placementSheet] },
    });

    const pages = screen.getAllByTestId("print-page");
    expect(pages.length).toBe(4);
    expect(screen.queryByTestId("print-stage-name")).toBeNull();
    expect(screen.queryByTestId("print-target-time")).toBeNull();

    const fullHeader = screen.getByTestId("print-header");
    expect(fullHeader).toHaveTextContent("Bia");
    expect(fullHeader).toHaveTextContent("F-0043");
    expect(fullHeader).toHaveTextContent("página 1/4");
    expect(fullHeader).toHaveTextContent("Acertos ___ / 36");
    expect(fullHeader).toHaveTextContent(
      "Pode parar quando ficar muito difícil.",
    );

    const compactHeaders = screen.getAllByTestId("print-header-compact");
    expect(compactHeaders.length).toBe(3);
    expect(compactHeaders[0]).toHaveTextContent("Bia • F-0043 • página 2/4");
    expect(compactHeaders[1]).toHaveTextContent("Bia • F-0043 • página 3/4");
    expect(compactHeaders[2]).toHaveTextContent("Bia • F-0043 • página 4/4");

    const grids = screen.getAllByTestId("print-questions-grid");
    expect(grids.length).toBe(4);
    for (const grid of grids) {
      expect(grid.querySelectorAll(".print-question").length).toBe(9);
    }
  });

  it("AnswerKeyDoc exibe código, etapas agrupadas de 4 em 4 no placement e respostas numeradas", () => {
    const ak: AnswerKey = {
      worksheet_id: "ws-pl",
      short_code: "F-0043",
      kind: "placement",
      stage_id: null,
      items: [
        { position: 1, stage_id: "addition.01", expected_display: "3" },
        { position: 2, stage_id: "addition.01", expected_display: "4" },
        { position: 3, stage_id: "addition.01", expected_display: "5" },
        { position: 4, stage_id: "addition.01", expected_display: "2" },
        { position: 5, stage_id: "addition.02", expected_display: "9" },
      ],
    };

    render(AnswerKeyDoc, { props: { answerKey: ak } });
    expect(screen.getByTestId("answer-key-code")).toHaveTextContent("F-0043");
    expect(screen.getByTestId("answer-key-placement-groups")).toHaveTextContent(
      "Somas até 5",
    );
    expect(screen.getByTestId("answer-key-placement-groups")).toHaveTextContent(
      "Somas até 10",
    );
    expect(screen.getByTestId("ak-item-1")).toHaveTextContent("1. 3");
  });

  it("WorksheetGradeForm navega com Enter, usa atalhos c/e, desabilita envio até completar e abre Dialog", async () => {
    const onSubmit = vi.fn();
    const onRequestAnswerKey = vi.fn();
    const smallSheet: PrintableWorksheet = {
      worksheet_id: "ws-grade-1",
      short_code: "F-0099",
      kind: "practice",
      student_name: "Lucas",
      track: "addition",
      stage_id: "addition.01",
      created_at: "2026-12-03T12:00:00Z",
      question_count: 2,
      questions: [
        { position: 1, prompt: "2 + 1", answer_kind: "integer" },
        { position: 2, prompt: "1 + 3", answer_kind: "integer" },
      ],
    };
    const key: AnswerKey = {
      worksheet_id: "ws-grade-1",
      short_code: "F-0099",
      kind: "practice",
      stage_id: "addition.01",
      items: [
        { position: 1, stage_id: "addition.01", expected_display: "3" },
        { position: 2, stage_id: "addition.01", expected_display: "4" },
      ],
    };

    render(WorksheetGradeForm, {
      props: {
        worksheet: smallSheet,
        answerKey: key,
        onRequestAnswerKey,
        onSubmit,
      },
    });

    // Botão desabilitado sem tempo
    const submitBtn = screen.getByTestId("grade-submit-btn");
    expect(submitBtn).toBeDisabled();

    // Enter no campo 1 move foco para campo 2
    const input1 = screen.getByTestId("grade-ans-input-1");
    const input2 = screen.getByTestId("grade-ans-input-2");
    input1.focus();
    await fireEvent.keyDown(input1, { key: "Enter" });
    expect(document.activeElement).toBe(input2);

    // Alterna para modo Marcação e usa atalhos 'c' e 'e'
    await fireEvent.click(screen.getByTestId("grade-mode-marks"));
    expect(submitBtn).toBeDisabled();

    const row1 = screen.getByTestId("grade-mark-row-1");
    const row2 = screen.getByTestId("grade-mark-row-2");
    await fireEvent.keyDown(row1, { key: "c" });
    await fireEvent.keyDown(row2, { key: "e" });

    // Ainda desabilitado sem tempo
    expect(submitBtn).toBeDisabled();
    await fireEvent.input(screen.getByTestId("grade-time-minutes"), {
      target: { value: "2" },
    });
    expect(submitBtn).not.toBeDisabled();

    // Abre Dialog de confirmação e confirma
    await fireEvent.click(submitBtn);
    expect(
      screen.getByRole("dialog", { name: "Confirmar correção?" }),
    ).toBeInTheDocument();
    await fireEvent.click(screen.getByTestId("confirm-grade-submit-btn"));
    expect(onSubmit).toHaveBeenCalledWith(
      {
        mode: "marks",
        marks: [
          { position: 1, correct: true },
          { position: 2, correct: false },
        ],
      },
      120,
    );
  });
});
