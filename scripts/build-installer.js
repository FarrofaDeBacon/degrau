#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import process from "node:process";

const extraArgs = process.argv.slice(2);
if (extraArgs.includes("--no-bundle")) {
  console.error(
    "ERRO: build:installer gera instaladores oficiais de produção e não aceita --no-bundle.",
  );
  console.error(
    "Para compilar um binário avulso de teste (canal 'teste'), use: pnpm tauri build --no-bundle",
  );
  process.exit(1);
}

console.log("Compilando instalador oficial do Degrau (DEGRAU_CHANNEL=prod)...");

const result = spawnSync("pnpm", ["tauri", "build", ...extraArgs], {
  stdio: "inherit",
  shell: true,
  env: {
    ...process.env,
    DEGRAU_CHANNEL: "prod",
  },
});

if (result.error) {
  console.error("ERRO ao executar pnpm tauri build:", result.error.message);
  process.exit(1);
}

process.exit(result.status ?? 1);
