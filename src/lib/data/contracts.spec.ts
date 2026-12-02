import { beforeEach, describe, expect, it } from "vitest";
import { getSystemRepository, setSystemRepository } from "./index";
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

describe("Contratos IPC Rust <-> TypeScript (Fase 0)", () => {
  beforeEach(() => {
    setSystemRepository(null);
    resetMockSystemState();
  });

  it("contém todas as fixtures dos comandos registrados na Fase 0", () => {
    const keys = Object.keys(fixtureModules);
    expect(keys.length).toBe(3);
  });

  it("cada fixture segue a estrutura canônica e coerente com o nome do arquivo", () => {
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
    expect(typeof saved.id).toBe("string");
    expect(typeof saved.created_at).toBe("string");

    const after = await repo.getSetting("ui.theme_preference");
    expect(after?.setting_value).toBe("dark");
  });
});
