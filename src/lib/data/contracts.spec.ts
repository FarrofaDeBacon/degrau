import { beforeEach, describe, expect, it } from "vitest";
import {
  getBackupRepository,
  getBlockRepository,
  getCatalogRepository,
  getDailyRepository,
  getPanelRepository,
  getPlacementRepository,
  getProgressRepository,
  getReportRepository,
  getStudentRepository,
  getSystemRepository,
  getWorksheetRepository,
  PanelSessionExpiredError,
  ParentSessionRequiredError,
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
  TrackLockedError,
} from "./index";
import { resetMockBackendState } from "./mock-backend";
import { resetMockBackupState } from "./mock-backup-repository";
import { resetMockPanelState } from "./mock-panel-repository";
import { resetMockSystemState } from "./mock-system-repository";

interface ContractFixture {
  command: string;
  has_return_value: boolean;
  sample_output: unknown;
  sample_errors: Record<string, string>;
}

const fixtureModules = import.meta.glob<ContractFixture>(
  "./fixtures/contracts/*.json",
  { eager: true, import: "default" },
);

describe("Contratos IPC Rust <-> TypeScript (Fases 0 a 11)", () => {
  beforeEach(() => {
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
  });

  it("contém todas as 58 fixtures dos comandos registrados", () => {
    const keys = Object.keys(fixtureModules);
    expect(keys.length).toBe(58);
  });

  it("cada fixture segue a estrutura canônica e start_block/start_placement/get_worksheet_for_print não vazam gabarito", () => {
    for (const [filePath, fixture] of Object.entries(fixtureModules)) {
      const expectedName = filePath
        .replace("./fixtures/contracts/", "")
        .replace(".json", "");
      expect(fixture.command).toBe(expectedName);
      expect(typeof fixture.has_return_value).toBe("boolean");
      expect(fixture.sample_errors).toBeDefined();
      if (fixture.has_return_value) {
        expect(fixture.sample_output).not.toBeNull();
      }
    }

    const startBlockFixture =
      fixtureModules["./fixtures/contracts/start_block.json"];
    const rawBlock = JSON.stringify(startBlockFixture.sample_output);
    expect(rawBlock).not.toContain('"answer"');
    expect(rawBlock).not.toContain("error_tags");

    const startPlacementFixture =
      fixtureModules["./fixtures/contracts/start_placement.json"];
    const rawPlacement = JSON.stringify(startPlacementFixture.sample_output);
    expect(rawPlacement).not.toContain('"answer"');
    expect(rawPlacement).not.toContain("stage_id");
    expect(rawPlacement).not.toContain("error_tags");

    const printWorksheetFixture =
      fixtureModules["./fixtures/contracts/get_worksheet_for_print.json"];
    const rawWorksheet = JSON.stringify(printWorksheetFixture.sample_output);
    expect(rawWorksheet).not.toContain('"answer"');
    expect(rawWorksheet).not.toContain("expected_display");
    expect(rawWorksheet).not.toContain("error_tags");

    const exportBackupFixture =
      fixtureModules["./fixtures/contracts/export_backup.json"];
    expect(JSON.stringify(exportBackupFixture.sample_output)).not.toContain(
      ":\\",
    );

    const pickBackupFixture =
      fixtureModules["./fixtures/contracts/pick_backup_to_restore.json"];
    expect(JSON.stringify(pickBackupFixture.sample_output)).not.toContain(
      "path",
    );

    const panelStatusFixture =
      fixtureModules["./fixtures/contracts/get_panel_status.json"];
    expect(JSON.stringify(panelStatusFixture.sample_output)).not.toContain(
      "$argon2",
    );
    expect(JSON.stringify(panelStatusFixture.sample_output)).not.toContain(
      "pin_hash",
    );
  });

  it("SystemRepository devolve tipos concretos compatíveis com as fixtures", async () => {
    const repo = getSystemRepository();

    const status = await repo.getAppStatus();
    expect(typeof status.app_version).toBe("string");
    expect(status.database_ready).toBe(true);
    expect(typeof status.student_count).toBe("number");

    const before = await repo.getSetting("ui.theme_preference");
    expect(before).toBeNull();

    const saved = await repo.setSetting({
      key: "ui.theme_preference",
      value: "dark",
    });
    expect(saved.setting_key).toBe("ui.theme_preference");
    expect(saved.setting_value).toBe("dark");
  });

  it("repositórios de aluno, nivelamento, bloco e sessão diária cumprem o fluxo completo", async () => {
    const studentRepo = getStudentRepository();
    const progressRepo = getProgressRepository();
    const blockRepo = getBlockRepository();
    const placementRepo = getPlacementRepository();
    const dailyRepo = getDailyRepository();

    const student = await studentRepo.createStudent({
      name: "Lucas",
      birth_year: 2015,
    });
    await studentRepo.setCurrentStudent(student.id);
    const current = await studentRepo.getCurrentStudent();
    expect(current?.id).toBe(student.id);

    const renamed = await studentRepo.updateStudent({
      id: student.id,
      name: "Lucas Silva",
      birth_year: 2015,
    });
    expect(renamed.name).toBe("Lucas Silva");

    // Nivelamento rápido (2 pulos na etapa 01 => placed addition.01)
    let pStep = await placementRepo.startPlacement(student.id, "addition");
    expect(pStep.status).toBe("in_progress");
    if (pStep.status === "in_progress") {
      expect(JSON.stringify(pStep)).not.toContain('"answer"');
      expect(JSON.stringify(pStep)).not.toContain("stage_id");
      pStep = await placementRepo.placementAnswer(pStep.placement_id, "");
    }
    if (pStep.status === "in_progress") {
      pStep = await placementRepo.placementAnswer(pStep.placement_id, "");
    }
    expect(pStep.status).toBe("finished");

    // Plano diário e bloco
    const planBefore = await dailyRepo.getDailyPlan(student.id, -180);
    expect(planBefore.planned_blocks).toBe(3);
    expect(planBefore.next_track).toBe("addition");

    await dailyRepo.setDailyBlockCount(2);
    const started = await blockRepo.startBlock(student.id, "addition", -180);
    expect(started.question_count).toBe(20);
    expect(JSON.stringify(started)).not.toContain('"answer"');

    const answers = started.questions.map((q) => {
      const [a, , b] = q.prompt.split(" ");
      return {
        position: q.position,
        given_answer: String(Number(a) + Number(b)),
        elapsed_ms: 3000,
      };
    });
    const submitted = await blockRepo.submitBlock(started.block_id, answers);
    expect(submitted.evaluation.outcome).toBe("advance");

    const planAfter = await dailyRepo.getDailyPlan(student.id, -180);
    expect(planAfter.planned_blocks).toBe(2);
    expect(planAfter.completed_blocks).toBe(1);
    expect(planAfter.streak_days).toBe(1);

    const updatedProgress = await progressRepo.getProgress(student.id);
    const addition = updatedProgress.tracks.find((t) => t.track === "addition");
    expect(addition?.current_stage).toBe("addition.02");

    await studentRepo.archiveStudent(student.id);
    expect(await studentRepo.getCurrentStudent()).toBeNull();
  });

  it("WorksheetRepository cumpre geração, impressão sem gabarito, gabarito separado e correção", async () => {
    const studentRepo = getStudentRepository();
    const wsRepo = getWorksheetRepository();

    const student = await studentRepo.createStudent({ name: "Marina" });
    const created = await wsRepo.createWorksheets(
      student.id,
      "addition",
      null,
      2,
    );
    expect(created.length).toBe(2);
    expect(created[0].short_code).toBe("F-0001");

    const printable = await wsRepo.getWorksheetForPrint(
      created[0].worksheet_id,
    );
    expect(printable.questions.length).toBe(20);
    expect(JSON.stringify(printable)).not.toContain('"answer"');
    expect(JSON.stringify(printable)).not.toContain("expected_display");

    const key = await wsRepo.getAnswerKey(created[0].worksheet_id);
    expect(key.items.length).toBe(20);

    const graded = await wsRepo.gradeWorksheet(
      student.id,
      created[0].worksheet_id,
      {
        mode: "answers",
        answers: key.items.map((i) => ({
          position: i.position,
          given_answer: i.expected_display,
        })),
      },
      120,
      -180,
    );
    expect(graded.progress_applied).toBe(true);
    expect(graded.evaluation.outcome).toBe("advance");

    // Folha de nivelamento -> corrigir com Parou aqui -> consultar resultado detalhado
    const placementWs = await wsRepo.createPlacementWorksheet(
      student.id,
      "addition",
    );
    const pKey = await wsRepo.getAnswerKey(placementWs.worksheet_id);
    const pRes = await wsRepo.gradePlacementWorksheet(
      student.id,
      placementWs.worksheet_id,
      {
        mode: "answers",
        answers: pKey.items.map((it, idx) => ({
          position: it.position,
          given_answer: idx < 4 ? it.expected_display : idx === 4 ? "999" : "",
        })),
      },
      425,
    );
    expect(pRes.placed_stage).toBe("addition.01");

    const detail = await wsRepo.getPlacementResult(placementWs.worksheet_id);
    expect(detail.details_available).toBe(true);
    expect(detail.short_code).toBe(placementWs.short_code);
    expect(detail.total_seconds).toBe(425);
    expect(detail.placed_stage).toBe("addition.01");
    expect(detail.last_mastered).toBe("addition.01");
    expect(detail.not_done_count).toBe(pKey.items.length - 5);
    expect(detail.stages[0]?.mastered).toBe(true);
    expect(detail.stages[1]?.mastered).toBe(false);
    expect(detail.items[4]?.status).toBe("wrong");
    expect(detail.items[4]?.given_answer).toBe("999");
    expect(detail.items[5]?.status).toBe("not_done");

    // Exportação de PDF (folha de treino, gabarito e nivelamento) + pasta
    expect(await wsRepo.getPdfExportFolder()).toBeNull();
    const chosenFolder = await wsRepo.choosePdfExportFolder();
    expect(chosenFolder).toBeTruthy();
    expect(await wsRepo.getPdfExportFolder()).toBe(chosenFolder);

    const exportedSheet = await wsRepo.exportWorksheetPdfs(
      [created[0].worksheet_id],
      "sheet",
    );
    expect(exportedSheet?.files[0]?.file_name).toBe("Soma_Nivel01_F-0001.pdf");

    const exportedKey = await wsRepo.exportWorksheetPdfs(
      [created[0].worksheet_id],
      "answer_key",
    );
    expect(exportedKey?.files[0]?.file_name).toBe(
      "Soma_Nivel01_F-0001_Gabarito.pdf",
    );

    const exportedPlacement = await wsRepo.exportWorksheetPdfs(
      [placementWs.worksheet_id],
      "sheet",
    );
    expect(exportedPlacement?.files[0]?.file_name).toBe(
      `Nivelamento_Soma_${placementWs.short_code}.pdf`,
    );
  });

  it("BackupRepository cumpre exportação, inspeção, restauração em duas etapas e armazenamento", async () => {
    const backupRepo = getBackupRepository();

    const exported = await backupRepo.exportBackup();
    expect(exported).not.toBeNull();
    expect(exported?.file_name).toContain("degrau-backup-");

    const candidate = await backupRepo.pickBackupToRestore();
    expect(candidate).not.toBeNull();
    expect(candidate?.info.schema_version).toBe(4);

    const staged = await backupRepo.restoreBackup(candidate!.token);
    expect(staged.staged).toBe(true);
    expect(staged.requires_reopen).toBe(true);

    const storage = await backupRepo.getStorageInfo();
    expect(storage.schema_version).toBe(4);
    expect(storage.app_version).toContain("0.15.0");

    const support = await backupRepo.getSupportInfo();
    expect(support.app_version).toContain("0.15.0");
    expect(support.formatted_text).toContain("Degrau");
  });

  it("PanelRepository e ReportRepository cumprem criação de PIN, ritmo, guarda em ações destrutivas, relatórios e expiração", async () => {
    const panelRepo = getPanelRepository();
    const reportRepo = getReportRepository();
    const studentRepo = getStudentRepository();
    const backupRepo = getBackupRepository();

    const before = await panelRepo.getPanelStatus();
    expect(before.pin_configured).toBe(false);

    const setup = await panelRepo.setupParentPin("1234", "1234");
    expect(setup.recovery_code.length).toBe(14);

    // Com PIN configurado, arquivar e restaurar sem token exigem sessão do painel
    const st = await studentRepo.createStudent({ name: "Guarda" });
    await expect(studentRepo.archiveStudent(st.id)).rejects.toBeInstanceOf(
      ParentSessionRequiredError,
    );
    await expect(backupRepo.pickBackupToRestore()).rejects.toBeInstanceOf(
      ParentSessionRequiredError,
    );

    const unlocked = await panelRepo.unlockParentPanel("1234");
    expect(unlocked.idle_timeout_seconds).toBe(600);

    // Ritmo de tempo por aluno
    expect(await panelRepo.getStudentPace(unlocked.token, st.id)).toBe(100);
    expect(await panelRepo.setStudentPace(unlocked.token, st.id, 150)).toBe(
      150,
    );
    expect(await panelRepo.getStudentPace(unlocked.token, st.id)).toBe(150);

    // Com token válido, arquivar funciona normalmente
    await studentRepo.archiveStudent(st.id, unlocked.token);

    const students = await reportRepo.listPanelStudents(unlocked.token);
    expect(students.length).toBeGreaterThanOrEqual(2);
    expect(students.some((s) => s.archived)).toBe(true);

    const overview = await reportRepo.getStudentOverview(
      unlocked.token,
      students[0].id,
      30,
      -180,
    );
    expect(overview.tracks.length).toBe(9);

    const daily = await reportRepo.getDailyActivity(
      unlocked.token,
      students[0].id,
      7,
      -180,
    );
    expect(daily.length).toBe(7);

    const streaks = await reportRepo.getStreaks(
      unlocked.token,
      students[0].id,
      -180,
    );
    expect(streaks.longest_streak_days).toBeGreaterThanOrEqual(
      streaks.current_streak_days,
    );

    const errors = await reportRepo.getCommonErrors(
      unlocked.token,
      students[0].id,
      30,
      -180,
    );
    expect(errors.top_tags.length).toBeGreaterThan(0);

    const history = await reportRepo.getBlockHistory(
      unlocked.token,
      students[0].id,
      50,
      0,
      -180,
    );
    expect(history.items.length).toBeGreaterThan(0);

    const detail = await reportRepo.getBlockDetail(
      unlocked.token,
      history.items[0].block_result_id,
    );
    expect(detail.length).toBeGreaterThan(0);

    await panelRepo.lockParentPanel(unlocked.token);
    await expect(
      reportRepo.listPanelStudents(unlocked.token),
    ).rejects.toBeInstanceOf(PanelSessionExpiredError);
  });

  it("CatalogRepository cumpre catálogo de 9 trilhas, bloqueio de factors/fractions/decimals/percent/powers, liberação manual e intro_seen", async () => {
    const catalogRepo = getCatalogRepository();
    const studentRepo = getStudentRepository();
    const blockRepo = getBlockRepository();
    const panelRepo = getPanelRepository();

    const catalog = await catalogRepo.listTrackCatalog();
    expect(catalog.map((c) => c.track)).toEqual([
      "addition",
      "subtraction",
      "multiplication",
      "division",
      "factors",
      "fractions",
      "decimals",
      "percent",
      "powers",
    ]);

    const student = await studentRepo.createStudent({ name: "Nina" });
    const statuses = await catalogRepo.getTrackStatus(student.id);
    const factors = statuses.find((s) => s.track === "factors");
    expect(factors?.unlocked).toBe(false);
    expect(factors?.reason).toBe("locked");
    const fractions = statuses.find((s) => s.track === "fractions");
    expect(fractions?.unlocked).toBe(false);
    expect(fractions?.reason).toBe("locked");
    const decimals = statuses.find((s) => s.track === "decimals");
    expect(decimals?.unlocked).toBe(false);
    expect(decimals?.reason).toBe("locked");
    const percent = statuses.find((s) => s.track === "percent");
    expect(percent?.unlocked).toBe(false);
    expect(percent?.reason).toBe("locked");
    const powers = statuses.find((s) => s.track === "powers");
    expect(powers?.unlocked).toBe(false);
    expect(powers?.reason).toBe("locked");

    await expect(
      blockRepo.startBlock(student.id, "factors", -180),
    ).rejects.toBeInstanceOf(TrackLockedError);
    await expect(
      blockRepo.startBlock(student.id, "fractions", -180),
    ).rejects.toBeInstanceOf(TrackLockedError);
    await expect(
      blockRepo.startBlock(student.id, "decimals", -180),
    ).rejects.toBeInstanceOf(TrackLockedError);
    await expect(
      blockRepo.startBlock(student.id, "percent", -180),
    ).rejects.toBeInstanceOf(TrackLockedError);
    await expect(
      blockRepo.startBlock(student.id, "powers", -180),
    ).rejects.toBeInstanceOf(TrackLockedError);

    await panelRepo.setupParentPin("4321", "4321");
    const { token } = await panelRepo.unlockParentPanel("4321");
    const unlocked = await panelRepo.setTrackUnlocked(
      token,
      student.id,
      "factors",
      true,
    );
    expect(unlocked.unlocked).toBe(true);
    expect(unlocked.reason).toBe("parent_unlocked");

    const started = await blockRepo.startBlock(student.id, "factors", -180);
    expect(started.stage_intro_seen).toBe(false);
    expect(started.questions[0]?.layout).toBe("blank");

    await catalogRepo.markStageIntroSeen(student.id, "factors.01");
    const started2 = await blockRepo.startBlock(student.id, "factors", -180);
    expect(started2.stage_intro_seen).toBe(true);
  });
});
