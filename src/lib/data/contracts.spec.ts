import { beforeEach, describe, expect, it } from "vitest";
import {
  getBlockRepository,
  getProgressRepository,
  getStudentRepository,
  getSystemRepository,
  setBlockRepository,
  setProgressRepository,
  setStudentRepository,
  setSystemRepository,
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

describe("Contratos IPC Rust <-> TypeScript (Fases 0 e 3)", () => {
  beforeEach(() => {
    setSystemRepository(null);
    setStudentRepository(null);
    setProgressRepository(null);
    setBlockRepository(null);
    resetMockSystemState();
    resetMockBackendState();
  });

  it("contém todas as 8 fixtures dos comandos registrados", () => {
    const keys = Object.keys(fixtureModules);
    expect(keys.length).toBe(8);
  });

  it("cada fixture segue a estrutura canônica e start_block não vaza gabarito", () => {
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

    const startFixture =
      fixtureModules["./fixtures/contracts/start_block.json"];
    const raw = JSON.stringify(startFixture.sample_output);
    expect(raw).not.toContain('"answer"');
    expect(raw).not.toContain("error_tags");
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

  it("StudentRepository, ProgressRepository e BlockRepository cumprem o fluxo completo do bloco", async () => {
    const studentRepo = getStudentRepository();
    const progressRepo = getProgressRepository();
    const blockRepo = getBlockRepository();

    const student = await studentRepo.createStudent({ name: "Lucas" });
    const students = await studentRepo.listStudents();
    expect(students.length).toBe(1);
    expect(students[0].id).toBe(student.id);

    const initialProgress = await progressRepo.getProgress(student.id);
    expect(initialProgress.tracks.length).toBe(4);
    expect(initialProgress.tracks[0].current_stage).toBe("addition.01");

    const started = await blockRepo.startBlock(student.id, "addition");
    expect(started.question_count).toBe(20);
    expect(started.questions.length).toBe(20);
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
    expect(submitted.evaluation.accuracy_percent).toBe(100);
    expect(submitted.review.length).toBe(0);

    const updatedProgress = await progressRepo.getProgress(student.id);
    const addition = updatedProgress.tracks.find((t) => t.track === "addition");
    expect(addition?.current_stage).toBe("addition.02");
  });
});
