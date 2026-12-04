import { beforeEach, describe, expect, it } from "vitest";
import {
  getBlockRepository,
  getDailyRepository,
  getPlacementRepository,
  getProgressRepository,
  getStudentRepository,
  getSystemRepository,
  getWorksheetRepository,
  setBlockRepository,
  setDailyRepository,
  setPlacementRepository,
  setProgressRepository,
  setStudentRepository,
  setSystemRepository,
  setWorksheetRepository,
} from "./index";
import { resetMockBackendState } from "./mock-backend";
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

describe("Contratos IPC Rust <-> TypeScript (Fases 0, 3, 4 e 5)", () => {
  beforeEach(() => {
    setSystemRepository(null);
    setStudentRepository(null);
    setProgressRepository(null);
    setBlockRepository(null);
    setPlacementRepository(null);
    setDailyRepository(null);
    setWorksheetRepository(null);
    resetMockSystemState();
    resetMockBackendState();
  });

  it("contém todas as 25 fixtures dos comandos registrados", () => {
    const keys = Object.keys(fixtureModules);
    expect(keys.length).toBe(25);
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
  });
});
