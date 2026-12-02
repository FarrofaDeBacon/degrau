#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { checkFrozenMigrations } from "./check-migrations.js";

function runGit(args, cwd) {
  return execFileSync("git", args, { cwd, encoding: "utf8", stdio: "pipe" });
}

const tmpDir = fs.mkdtempSync(
  path.join(os.tmpdir(), "degrau-migration-freeze-test-"),
);

try {
  runGit(["init", "-b", "main"], tmpDir);
  runGit(["config", "user.name", "Test Runner"], tmpDir);
  runGit(["config", "user.email", "test@degrau.local"], tmpDir);

  const migDir = path.join(tmpDir, "crates", "store-sqlite", "migrations");
  fs.mkdirSync(migDir, { recursive: true });

  const mig1 = path.join(migDir, "0001_init.sql");
  const mig3 = path.join(migDir, "0003_worksheets.sql");
  fs.writeFileSync(mig1, "CREATE TABLE student (id TEXT PRIMARY KEY);\n");
  fs.writeFileSync(mig3, "CREATE TABLE worksheet (id TEXT PRIMARY KEY);\n");

  runGit(["add", "."], tmpDir);
  runGit(["commit", "-m", "chore: base migrations"], tmpDir);

  // 1. Alterar migração congelada -> deve falhar
  runGit(["checkout", "-b", "cenario-1"], tmpDir);
  fs.appendFileSync(mig1, "-- alteracao indevida\n");
  runGit(["add", "."], tmpDir);
  runGit(["commit", "-m", "test: altera 0001"], tmpDir);
  const res1 = checkFrozenMigrations(tmpDir, "main");
  if (res1.passed) throw new Error("Cenário 1 deveria falhar");

  // 2. Remover migração congelada -> deve falhar
  runGit(["checkout", "main"], tmpDir);
  runGit(["checkout", "-b", "cenario-2"], tmpDir);
  fs.unlinkSync(mig3);
  runGit(["add", "-u"], tmpDir);
  runGit(["commit", "-m", "test: remove 0003"], tmpDir);
  const res2 = checkFrozenMigrations(tmpDir, "main");
  if (res2.passed) throw new Error("Cenário 2 deveria falhar");

  // 3. Versão menor que a maior da base (0002 < 0003) -> deve falhar
  runGit(["checkout", "main"], tmpDir);
  runGit(["checkout", "-b", "cenario-3"], tmpDir);
  fs.writeFileSync(
    path.join(migDir, "0002_retroativa.sql"),
    "CREATE TABLE x (id TEXT PRIMARY KEY);\n",
  );
  runGit(["add", "."], tmpDir);
  runGit(["commit", "-m", "test: versao retroativa"], tmpDir);
  const res3 = checkFrozenMigrations(tmpDir, "main");
  if (res3.passed) throw new Error("Cenário 3 deveria falhar");

  // 4. Nova migração sequencial válida (0004) -> deve passar
  runGit(["checkout", "main"], tmpDir);
  runGit(["checkout", "-b", "cenario-4"], tmpDir);
  fs.writeFileSync(
    path.join(migDir, "0004_valid.sql"),
    "CREATE TABLE y (id TEXT PRIMARY KEY);\n",
  );
  runGit(["add", "."], tmpDir);
  runGit(["commit", "-m", "feat: adiciona 0004"], tmpDir);
  const res4 = checkFrozenMigrations(tmpDir, "main");
  if (!res4.passed) throw new Error("Cenário 4 deveria passar");

  console.log("OK: Todos os 4 cenários de check-migrations passaram.");
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
