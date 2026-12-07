#!/usr/bin/env node
import { spawnSync } from "child_process";

const steps = [
  { name: "Alinhamento de Versões (check-versions)", command: "node", args: ["scripts/check-versions.js"] },
  { name: "Canal de Build (check-channel)", command: "node", args: ["scripts/check-channel.js"] },
  { name: "SvelteKit Check & Typecheck", command: "pnpm", args: ["check"] },
  { name: "Lint de Código", command: "pnpm", args: ["lint"] },
  { name: "Cores hardcoded (check-no-hardcoded-colors)", command: "node", args: ["scripts/check-no-hardcoded-colors.js"] },
  { name: "Testes Unitários Frontend (Vitest)", command: "pnpm", args: ["test:run"] },
  { name: "Build Frontend de Produção (sem mocks)", command: "pnpm", args: ["build"] },
  { name: "Ausência de Mocks no Pacote (check-no-mocks-in-build)", command: "node", args: ["scripts/check-no-mocks-in-build.js"] },
  { name: "Verificação Offline (check-offline)", command: "node", args: ["scripts/check-offline.js"] },
  { name: "Autoteste Offline (test-check-offline)", command: "node", args: ["scripts/test-check-offline.js"] },
  { name: "Congelamento de Migrações (check-migrations)", command: "node", args: ["scripts/check-migrations.js"] },
  { name: "Rustfmt Check", command: "cargo", args: ["fmt", "--all", "--", "--check"] },
  { name: "Clippy Linter (Workspace)", command: "cargo", args: ["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"] },
  { name: "Testes Unitários Rust Workspace", command: "cargo", args: ["test", "--workspace"] },
];

console.log("Iniciando Portão de Qualidade do Degrau (verify)...");
const startTime = Date.now();

for (let i = 0; i < steps.length; i++) {
  const step = steps[i];
  console.log(`\n[${i + 1}/${steps.length}] Executando: ${step.name}...`);
  const result = spawnSync(step.command, step.args, { stdio: "inherit", shell: true });
  if (result.status !== 0) {
    console.error(`\nFALHA no passo: ${step.name} (código de saída: ${result.status})`);
    process.exit(result.status || 1);
  }
}

const elapsedSec = ((Date.now() - startTime) / 1000).toFixed(1);
console.log(`\nTodos os ${steps.length} passos passaram com sucesso em ${elapsedSec}s!`);
process.exit(0);
