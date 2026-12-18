import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import {
  getDailyRepository,
  getPanelRepository,
  getStudentRepository,
  getWorksheetRepository,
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
} from "$lib/data";
import { resetMockBackendState } from "$lib/data/mock-backend";
import { resetMockBackupState } from "$lib/data/mock-backup-repository";
import { resetMockPanelState } from "$lib/data/mock-panel-repository";
import { resetMockSystemState } from "$lib/data/mock-system-repository";
import { panelSession } from "$lib/panel/session.svelte";
import HomePage from "../../routes/+page.svelte";
import PanelPage from "../../routes/panel/+page.svelte";

const gotoMock = vi.fn().mockResolvedValue(undefined);

vi.mock("$app/navigation", () => ({
  goto: (...args: unknown[]) => gotoMock(...args),
}));

describe("PR B — Cartões da Home (Folha de hoje / PDF) e Painel (Folhas e blocos por dia)", () => {
  beforeEach(() => {
    setupI18n();
    gotoMock.mockClear();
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

  it("exibe aviso sem elegíveis, botões Folha de hoje/PDF apenas em trilhas liberadas, e modo manual 0 com Imprimir 1 extra", async () => {
    const student = await getStudentRepository().createStudent({
      name: "Leo",
      birth_year: 2016,
    });
    await getStudentRepository().setCurrentStudent(student.id);

    // 1. Sem trilhas com progresso => mensagem calma "Faça o ponto de partida primeiro"
    const first = render(HomePage);
    await waitFor(() => {
      expect(
        first.getByTestId("track-today-plan-addition").textContent,
      ).toContain("Faça o ponto de partida primeiro");
    });
    expect(first.getByTestId("today-sheet-addition")).toBeTruthy();
    expect(first.getByTestId("today-pdf-addition")).toBeTruthy();
    expect(first.getByTestId("force-new-sheet-addition")).toBeTruthy();
    // Trilha bloqueada (fractions) não tem botões de folha/PDF
    expect(first.queryByTestId("today-sheet-fractions")).toBeNull();
    expect(first.queryByTestId("today-pdf-fractions")).toBeNull();
    first.unmount();

    // 2. Define override manual=0 em addition e manual=2 em subtraction
    const panelRepo = getPanelRepository();
    await panelRepo.setupParentPin("1234", "1234");
    const unlocked = await panelRepo.unlockParentPanel("1234");
    await getWorksheetRepository().setTrackSheetsPerDay(
      unlocked.token,
      student.id,
      "addition",
      0,
    );
    await getWorksheetRepository().setTrackSheetsPerDay(
      unlocked.token,
      student.id,
      "subtraction",
      2,
    );

    const second = render(HomePage);
    await waitFor(() => {
      expect(
        second.getByTestId("track-today-plan-addition").textContent,
      ).toContain("Sem folha hoje (definido pelos pais)");
    });
    expect(second.getByTestId("today-sheet-addition").textContent).toContain(
      "Imprimir 1 extra",
    );
    expect(
      second.getByTestId("track-today-plan-subtraction").textContent,
    ).toContain("Hoje: 2 folhas");

    // Clicar em PDF no cartão exibe banner calmo com Copiar caminho
    await fireEvent.click(second.getByTestId("today-pdf-subtraction"));
    await waitFor(() => {
      expect(second.getByTestId("home-pdf-saved-banner")).toBeTruthy();
    });
    expect(second.getByTestId("home-pdf-copy-path-btn")).toBeTruthy();
    second.unmount();
  });

  it("Painel dos pais exibe Folhas e blocos por dia (1 a 6 e Automático/0 a 5 por operação) e persiste alterações", async () => {
    const student = await getStudentRepository().createStudent({
      name: "Bia",
      birth_year: 2015,
    });
    await getStudentRepository().setCurrentStudent(student.id);
    const panelRepo = getPanelRepository();
    await panelRepo.setupParentPin("2468", "2468");
    const unlocked = await panelRepo.unlockParentPanel("2468");
    panelSession.unlock(unlocked.token, unlocked.idle_timeout_seconds);
    panelSession.selectedStudentId = student.id;

    const { getByTestId } = render(PanelPage);
    await waitFor(() => {
      expect(getByTestId("panel-paper-plan-section")).toBeTruthy();
    });

    // Todos os botões 1..6 visíveis
    for (let n = 1; n <= 6; n += 1) {
      expect(getByTestId(`panel-daily-blocks-${n}`)).toBeTruthy();
    }

    // Altera para 5 blocos por dia
    await fireEvent.click(getByTestId("panel-daily-blocks-5"));
    await waitFor(async () => {
      const plan = await getDailyRepository().getDailyPlan(student.id, -180);
      expect(plan.planned_blocks).toBe(5);
    });

    // Altera override da soma para 3 folhas
    const addSelect = getByTestId(
      "panel-track-sheets-addition",
    ) as HTMLSelectElement;
    await fireEvent.change(addSelect, { target: { value: "3" } });
    await waitFor(async () => {
      const pPlan = await getWorksheetRepository().getPaperPlan(
        student.id,
        -180,
      );
      const add = pPlan.tracks.find((t) => t.track === "addition");
      expect(add?.manual_sheets).toBe(3);
      expect(add?.source).toBe("parent");
    });
  });
});
