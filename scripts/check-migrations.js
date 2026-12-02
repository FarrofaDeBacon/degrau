#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import path from "node:path";
import { pathToFileURL } from "node:url";

function runGit(args, cwd) {
  return execFileSync("git", args, {
    cwd,
    encoding: "utf8",
    stdio: "pipe",
  }).trim();
}

function isMigrationFile(filePath) {
  return /^crates\/[^/]+\/migrations\/.+\.sql$/i.test(
    filePath.replace(/\\/g, "/"),
  );
}

function parseMigrationVersion(filePath) {
  const baseName = path.posix.basename(filePath.replace(/\\/g, "/"));
  const match = /^(\d+)_.+\.sql$/.exec(baseName);
  if (!match) return null;
  return Number.parseInt(match[1], 10);
}

export function checkFrozenMigrations(
  cwd = process.cwd(),
  baseRef = "origin/main",
) {
  try {
    let baseFilesRaw = "";
    try {
      baseFilesRaw = runGit(
        ["ls-tree", "-r", "--name-only", baseRef, "--", "crates"],
        cwd,
      );
    } catch {
      const fallbackRef = baseRef.replace(/^origin\//, "");
      baseFilesRaw = runGit(
        ["ls-tree", "-r", "--name-only", fallbackRef, "--", "crates"],
        cwd,
      );
      baseRef = fallbackRef;
    }

    const baseMigrationFiles = baseFilesRaw
      ? baseFilesRaw
          .split(/\r?\n/)
          .map((f) => f.trim())
          .filter(isMigrationFile)
      : [];

    const maxVersionByDir = new Map();
    const baseVersionsByDir = new Map();
    for (const filePath of baseMigrationFiles) {
      const norm = filePath.replace(/\\/g, "/");
      const dir = path.posix.dirname(norm);
      const version = parseMigrationVersion(norm);
      if (version === null) continue;
      const currentMax = maxVersionByDir.get(dir) ?? 0;
      if (version > currentMax) maxVersionByDir.set(dir, version);
      if (!baseVersionsByDir.has(dir)) baseVersionsByDir.set(dir, new Set());
      baseVersionsByDir.get(dir).add(version);
    }

    const diffStatusRaw = runGit(
      ["diff", "--name-status", `${baseRef}...HEAD`, "--", "crates"],
      cwd,
    );

    // Também verifica alterações não commitadas na working tree sobre migrações congeladas
    const workingStatusRaw = runGit(
      ["status", "--porcelain", "--", "crates"],
      cwd,
    );

    const diffLines = diffStatusRaw ? diffStatusRaw.split(/\r?\n/) : [];
    const violations = [];
    const added = [];
    const baseSet = new Set(
      baseMigrationFiles.map((f) => f.replace(/\\/g, "/")),
    );

    for (const line of diffLines) {
      if (!line.trim()) continue;
      const parts = line.split(/\t+/);
      const statusCode = parts[0].trim();
      const filePath = parts[1] ? parts[1].trim().replace(/\\/g, "/") : "";
      const secondPath = parts[2] ? parts[2].trim().replace(/\\/g, "/") : "";
      if (!isMigrationFile(filePath) && !isMigrationFile(secondPath)) {
        continue;
      }

      if (statusCode.startsWith("A")) {
        added.push(filePath);
      } else if (
        statusCode.startsWith("M") ||
        statusCode.startsWith("D") ||
        statusCode.startsWith("R") ||
        statusCode.startsWith("C")
      ) {
        const desc = statusCode.startsWith("M")
          ? "MODIFICADA"
          : statusCode.startsWith("D")
            ? "REMOVIDA"
            : "RENOMEADA";
        violations.push({ file: filePath, reason: desc });
      }
    }

    if (workingStatusRaw) {
      for (const line of workingStatusRaw.split(/\r?\n/)) {
        if (line.length < 4) continue;
        const statusCode = line.slice(0, 2);
        const filePath = line.slice(3).trim().replace(/\\/g, "/");
        if (!isMigrationFile(filePath)) continue;
        if (
          baseSet.has(filePath) &&
          (statusCode.includes("M") ||
            statusCode.includes("D") ||
            statusCode.includes("R"))
        ) {
          if (!violations.some((v) => v.file === filePath)) {
            violations.push({
              file: filePath,
              reason: "MODIFICADA NA WORKING TREE",
            });
          }
        }
      }
    }

    const seenNewVersionsByDir = new Map();
    for (const newFile of added) {
      const dir = path.posix.dirname(newFile);
      const version = parseMigrationVersion(newFile);
      if (version === null) {
        violations.push({
          file: newFile,
          reason: "NOME INVÁLIDO (esperado NNNN_descricao.sql)",
        });
        continue;
      }

      const maxBase = maxVersionByDir.get(dir) ?? 0;
      const baseVersions = baseVersionsByDir.get(dir) ?? new Set();
      if (!seenNewVersionsByDir.has(dir)) {
        seenNewVersionsByDir.set(dir, new Set());
      }
      const seenNew = seenNewVersionsByDir.get(dir);

      if (baseVersions.has(version) || seenNew.has(version)) {
        violations.push({
          file: newFile,
          reason: `VERSÃO DUPLICADA (${String(version).padStart(4, "0")})`,
        });
      } else if (version <= maxBase) {
        violations.push({
          file: newFile,
          reason: `VERSÃO MENOR OU IGUAL À MAIOR DA BASE (${String(version).padStart(4, "0")} <= ${String(maxBase).padStart(4, "0")})`,
        });
      }

      seenNew.add(version);
    }

    if (violations.length > 0) {
      const details = violations
        .map((v) => `  - [${v.reason}] ${v.file}`)
        .join("\n");
      return {
        passed: false,
        output: `FALHA: Violações de congelamento/versionamento de migrações em relação à ${baseRef}:\n${details}`,
      };
    }

    return {
      passed: true,
      output: `OK: Todas as migrações existentes na base ${baseRef} estão intactas.${added.length > 0 ? `\nNovas migrações válidas:\n${added.map((f) => "  + " + f).join("\n")}` : ""}`,
    };
  } catch (err) {
    return {
      passed: false,
      output: `ERRO na checagem de migrações: ${err.message}`,
    };
  }
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href
) {
  const baseRef = process.argv[2] || "origin/main";
  const result = checkFrozenMigrations(process.cwd(), baseRef);
  console.log(result.output);
  if (!result.passed) {
    process.exit(1);
  }
}
