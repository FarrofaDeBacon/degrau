#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const PROD_CHANNEL_PATTERNS = [
  /DEGRAU_CHANNEL\s*[:=]\s*["']?prod["']?/i,
  /\bDEGRAU_CHANNEL\b/,
];

function listFilesRecursive(dir) {
  if (!fs.existsSync(dir)) {
    return [];
  }
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...listFilesRecursive(full));
    } else if (entry.isFile()) {
      files.push(full);
    }
  }
  return files;
}

export function checkChannel(rootDir = process.cwd()) {
  const errors = [];

  // 1. Validar package.json
  const pkgPath = path.join(rootDir, "package.json");
  const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf-8"));
  const scripts = pkg.scripts ?? {};

  const installerScript = scripts["build:installer"];
  if (installerScript !== "node scripts/build-installer.js") {
    errors.push(
      `package.json: "build:installer" deve ser "node scripts/build-installer.js" (atual: ${JSON.stringify(installerScript)}).`,
    );
  }

  for (const [name, command] of Object.entries(scripts)) {
    if (name === "build:installer") {
      continue;
    }
    if (typeof command !== "string") {
      continue;
    }
    if (
      /\bDEGRAU_CHANNEL\b/i.test(command) ||
      command.includes("build-installer.js")
    ) {
      errors.push(
        `package.json: script "${name}" não pode referenciar DEGRAU_CHANNEL nem build-installer.js ("${command}").`,
      );
    }
  }

  // 2. Validar que scripts/build-installer.js define DEGRAU_CHANNEL="prod" e executa tauri build
  const buildInstallerPath = path.join(
    rootDir,
    "scripts",
    "build-installer.js",
  );
  if (!fs.existsSync(buildInstallerPath)) {
    errors.push("scripts/build-installer.js não encontrado.");
  } else {
    const content = fs.readFileSync(buildInstallerPath, "utf-8");
    if (!/DEGRAU_CHANNEL\s*:\s*["']prod["']/.test(content)) {
      errors.push(
        'scripts/build-installer.js deve definir DEGRAU_CHANNEL: "prod".',
      );
    }
    if (!/["']tauri["']\s*,\s*["']build["']/.test(content)) {
      errors.push('scripts/build-installer.js deve executar "tauri build".');
    }
  }

  // 3. Garantir que NENHUM outro script em scripts/ define DEGRAU_CHANNEL
  const scriptsDir = path.join(rootDir, "scripts");
  const allowedScriptFiles = new Set([
    path.normalize(path.join(scriptsDir, "build-installer.js")),
    path.normalize(path.join(scriptsDir, "check-channel.js")),
  ]);

  for (const file of listFilesRecursive(scriptsDir)) {
    if (allowedScriptFiles.has(path.normalize(file))) {
      continue;
    }
    const content = fs.readFileSync(file, "utf-8");
    if (PROD_CHANNEL_PATTERNS.some((re) => re.test(content))) {
      const rel = path.relative(rootDir, file).replace(/\\/g, "/");
      errors.push(
        `${rel}: nenhum script fora de scripts/build-installer.js pode definir ou manipular DEGRAU_CHANNEL.`,
      );
    }
  }

  // 4. Garantir que NENHUM workflow em .github/workflows/ define DEGRAU_CHANNEL
  const workflowsDir = path.join(rootDir, ".github", "workflows");
  for (const file of listFilesRecursive(workflowsDir)) {
    const content = fs.readFileSync(file, "utf-8");
    if (PROD_CHANNEL_PATTERNS.some((re) => re.test(content))) {
      const rel = path.relative(rootDir, file).replace(/\\/g, "/");
      errors.push(
        `${rel}: workflows de CI não podem definir DEGRAU_CHANNEL (CI deve sempre compilar no canal de teste).`,
      );
    }
  }

  // 5. Garantir que nenhum hook em .githooks/ define DEGRAU_CHANNEL
  const hooksDir = path.join(rootDir, ".githooks");
  for (const file of listFilesRecursive(hooksDir)) {
    const content = fs.readFileSync(file, "utf-8");
    if (PROD_CHANNEL_PATTERNS.some((re) => re.test(content))) {
      const rel = path.relative(rootDir, file).replace(/\\/g, "/");
      errors.push(`${rel}: hooks Git não podem definir DEGRAU_CHANNEL.`);
    }
  }

  // 6. Garantir que tauri.conf.json e src-tauri/src/ nunca definem porta de depuração remota
  const debugPortRe =
    /remote-debugging-port|WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS/i;
  const tauriConfPath = path.join(rootDir, "src-tauri", "tauri.conf.json");
  if (fs.existsSync(tauriConfPath)) {
    const confRaw = fs.readFileSync(tauriConfPath, "utf-8");
    if (debugPortRe.test(confRaw)) {
      errors.push(
        "src-tauri/tauri.conf.json: porta de depuração remota (remote-debugging-port) proibida na configuração.",
      );
    }
  }
  const tauriSrcDir = path.join(rootDir, "src-tauri", "src");
  for (const file of listFilesRecursive(tauriSrcDir)) {
    const content = fs.readFileSync(file, "utf-8");
    if (debugPortRe.test(content)) {
      const rel = path.relative(rootDir, file).replace(/\\/g, "/");
      errors.push(
        `${rel}: código Rust do aplicativo não pode habilitar remote-debugging-port.`,
      );
    }
  }

  return { ok: errors.length === 0, errors };
}

const isDirectRun =
  process.argv[1] &&
  path.resolve(process.argv[1]) ===
    path.resolve(fileURLToPath(import.meta.url));

if (isDirectRun) {
  const result = checkChannel(process.cwd());
  if (!result.ok) {
    console.error("FALHA na verificação do canal de build (check-channel):");
    for (const err of result.errors) {
      console.error(`  - ${err}`);
    }
    process.exit(1);
  }
  console.log(
    'OK: somente "build:installer" (scripts/build-installer.js) define DEGRAU_CHANNEL="prod"; nenhum outro script ou workflow de CI usa canal de produção.',
  );
  process.exit(0);
}
