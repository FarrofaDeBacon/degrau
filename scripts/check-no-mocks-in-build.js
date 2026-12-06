#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const FORBIDDEN_STRINGS = [
  "MockSystemRepository",
  "MockStudentRepository",
  "MockProgressRepository",
  "MockBlockRepository",
  "MockPlacementRepository",
  "MockDailyRepository",
  "MockWorksheetRepository",
  "MockBackupRepository",
  "MockPanelRepository",
  "MockReportRepository",
  "MockCatalogRepository",
  "mock-system-repository",
  "mock-student-repository",
  "mock-progress-repository",
  "mock-block-repository",
  "mock-placement-repository",
  "mock-daily-repository",
  "mock-worksheet-repository",
  "mock-backup-repository",
  "mock-panel-repository",
  "mock-report-repository",
  "mock-catalog-repository",
  "mock-backend",
  "resetMockSystemState",
  "resetMockBackendState",
  "resetMockPanelState",
  "0.1.0-dev",
  "0.7.0-dev",
  "0.8.0-dev",
  "0.9.0-dev",
  "0.10.0-dev",
  "0.11.0-dev",
  "0.12.0-dev",
  "dev-mock-banner",
];

const buildDir = path.resolve(process.cwd(), "build");

if (!fs.existsSync(buildDir)) {
  console.error(`Diretório de build não encontrado em: ${buildDir}`);
  console.error("Execute 'pnpm build' antes de rodar este script.");
  process.exit(1);
}

function scanDir(dir) {
  let files = [];
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  for (const entry of entries) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files = files.concat(scanDir(fullPath));
    } else if (
      entry.isFile() &&
      (entry.name.endsWith(".js") || entry.name.endsWith(".html"))
    ) {
      files.push(fullPath);
    }
  }
  return files;
}

const filesToScan = scanDir(buildDir);
const violations = [];

for (const filePath of filesToScan) {
  const content = fs.readFileSync(filePath, "utf-8");
  const relPath = path.relative(process.cwd(), filePath).replace(/\\/g, "/");

  for (const forbidden of FORBIDDEN_STRINGS) {
    if (content.includes(forbidden)) {
      violations.push({
        file: relPath,
        forbidden,
      });
    }
  }
}

if (violations.length > 0) {
  console.error(
    `FALHA: Encontradas ${violations.length} ocorrências de mocks no build de produção:`,
  );
  for (const v of violations) {
    console.error(`  - [${v.forbidden}] em ${v.file}`);
  }
  process.exit(1);
}

console.log(
  `OK: Nenhum mock encontrado nos ${filesToScan.length} arquivos do build de produção.`,
);
process.exit(0);
