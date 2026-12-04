#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

function readCargoPackageVersion(filePath) {
  const raw = fs.readFileSync(filePath, "utf-8");
  const lines = raw.split(/\r?\n/);
  let inPackage = false;
  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed.startsWith("[")) {
      inPackage = trimmed === "[package]";
      continue;
    }
    if (inPackage) {
      const match = trimmed.match(/^version\s*=\s*"([^"]+)"/);
      if (match) {
        return match[1];
      }
    }
  }
  return null;
}

function readJsonVersion(filePath) {
  const parsed = JSON.parse(fs.readFileSync(filePath, "utf-8"));
  return typeof parsed.version === "string" ? parsed.version : null;
}

export function checkVersions(rootDir = process.cwd()) {
  const targets = [
    {
      label: "package.json",
      file: path.join(rootDir, "package.json"),
      reader: readJsonVersion,
    },
    {
      label: "crates/core/Cargo.toml",
      file: path.join(rootDir, "crates", "core", "Cargo.toml"),
      reader: readCargoPackageVersion,
    },
    {
      label: "crates/store-sqlite/Cargo.toml",
      file: path.join(rootDir, "crates", "store-sqlite", "Cargo.toml"),
      reader: readCargoPackageVersion,
    },
    {
      label: "src-tauri/Cargo.toml",
      file: path.join(rootDir, "src-tauri", "Cargo.toml"),
      reader: readCargoPackageVersion,
    },
    {
      label: "src-tauri/tauri.conf.json",
      file: path.join(rootDir, "src-tauri", "tauri.conf.json"),
      reader: readJsonVersion,
    },
  ];

  const found = [];
  const errors = [];

  for (const target of targets) {
    if (!fs.existsSync(target.file)) {
      errors.push(`Arquivo não encontrado: ${target.label}`);
      continue;
    }
    try {
      const version = target.reader(target.file);
      if (!version) {
        errors.push(`Versão não encontrada em ${target.label}`);
      } else {
        found.push({ label: target.label, version });
      }
    } catch (err) {
      errors.push(`Falha ao ler ${target.label}: ${String(err)}`);
    }
  }

  const distinct = new Set(found.map((entry) => entry.version));
  if (distinct.size > 1) {
    errors.push(
      `Versões divergentes detectadas:\n${found
        .map((entry) => `  - ${entry.label}: ${entry.version}`)
        .join("\n")}`,
    );
  }

  if (errors.length > 0) {
    return {
      passed: false,
      version: null,
      errors,
    };
  }

  const [unifiedVersion] = [...distinct];
  return {
    passed: true,
    version: unifiedVersion ?? null,
    errors: [],
  };
}

const isDirectRun =
  process.argv[1] &&
  path.resolve(process.argv[1]) ===
    path.resolve(fileURLToPath(import.meta.url));

if (isDirectRun) {
  const result = checkVersions(process.cwd());
  if (!result.passed) {
    console.error("FALHA em check-versions:");
    for (const err of result.errors) {
      console.error(err);
    }
    process.exit(1);
  }
  console.log(
    `OK: Todas as versões do workspace estão alinhadas em ${result.version}.`,
  );
  process.exit(0);
}
