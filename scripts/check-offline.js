#!/usr/bin/env node
/**
 * Verificação automatizada de ausência de rede no código, dependências, CSP e pacote do Degrau.
 *
 * Limitação conhecida do runtime de plataforma (ver ADR-0006):
 * O componente WebView2 do Windows, fora do controle do Degrau, pode fazer conexões próprias
 * com a Microsoft na inicialização; nenhum dado do Degrau é enviado.
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

// Allowlist explícita de URLs técnicas/documentais embutidas por frameworks que NÃO geram tráfego de rede:
// - Namespaces XML/SVG/XLink/XHTML/MathML exigidos pela especificação DOM (createElementNS).
// - Comentário de licença MIT do Tailwind CSS v4 no arquivo .css compilado.
export const BUILD_URL_ALLOWLIST = [
  "http://www.w3.org/2000/svg",
  "http://www.w3.org/1999/xlink",
  "http://www.w3.org/1999/xhtml",
  "http://www.w3.org/1998/Math/MathML",
  "http://www.w3.org/2000/xmlns/",
  "https://tailwindcss.com",
];

// Prefixos documentais estáticos (ex.: mensagens de exceção interna do runtime Svelte 5).
export const BUILD_URL_PREFIX_ALLOWLIST = ["https://svelte.dev/e/"];

const FORBIDDEN_RUST_CRATES = [
  "tauri-plugin-http",
  "tauri-plugin-updater",
  "tauri-plugin-shell",
  "tauri-plugin-upload",
  "tauri-plugin-websocket",
  "reqwest",
  "ureq",
  "hyper",
  "surf",
  "awc",
  "isahc",
  "attohttpc",
  "tungstenite",
  "tokio-tungstenite",
];

const FORBIDDEN_NPM_PACKAGES = [
  "@tauri-apps/plugin-http",
  "@tauri-apps/plugin-updater",
  "@tauri-apps/plugin-shell",
  "@tauri-apps/plugin-upload",
  "@tauri-apps/plugin-websocket",
  "axios",
  "node-fetch",
  "got",
  "ky",
  "superagent",
  "undici",
  "ws",
  "socket.io",
  "socket.io-client",
];

const ALLOWED_CSP_HTTP_ORIGINS = new Set(["http://ipc.localhost"]);

const FORBIDDEN_SRC_APIS = [
  { label: "fetch(", regex: /\bfetch\s*\(/ },
  { label: "XMLHttpRequest", regex: /\bXMLHttpRequest\b/ },
  { label: "WebSocket", regex: /\bWebSocket\b/ },
  { label: "EventSource", regex: /\bEventSource\b/ },
  { label: "sendBeacon", regex: /\bsendBeacon\b/ },
];

function walkFiles(dir, predicate) {
  const results = [];
  if (!fs.existsSync(dir)) return results;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...walkFiles(fullPath, predicate));
    } else if (entry.isFile() && predicate(fullPath, entry.name)) {
      results.push(fullPath);
    }
  }
  return results;
}

function stripJsComments(source) {
  return source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "");
}

function checkCsp(rootDir, errors) {
  const confPath = path.join(rootDir, "src-tauri", "tauri.conf.json");
  if (!fs.existsSync(confPath)) {
    errors.push("src-tauri/tauri.conf.json não encontrado.");
    return;
  }

  let conf;
  try {
    conf = JSON.parse(fs.readFileSync(confPath, "utf-8"));
  } catch (err) {
    errors.push(`Falha ao analisar src-tauri/tauri.conf.json: ${String(err)}`);
    return;
  }

  const csp = conf?.app?.security?.csp;
  if (typeof csp !== "string" || csp.trim().length === 0) {
    errors.push(
      "CSP ausente ou vazia em src-tauri/tauri.conf.json (app.security.csp).",
    );
    return;
  }

  const directives = csp
    .split(";")
    .map((d) => d.trim())
    .filter(Boolean);

  for (const directive of directives) {
    const tokens = directive.split(/\s+/).slice(1);
    for (const token of tokens) {
      const lower = token.toLowerCase();
      if (
        lower === "*" ||
        lower === "http:" ||
        lower === "https:" ||
        lower === "ws:" ||
        lower === "wss:"
      ) {
        errors.push(
          `CSP contém origem ampla/proibida: '${token}' na diretiva '${directive}'.`,
        );
        continue;
      }
      if (
        lower.startsWith("http://") ||
        lower.startsWith("https://") ||
        lower.startsWith("ws://") ||
        lower.startsWith("wss://")
      ) {
        if (!ALLOWED_CSP_HTTP_ORIGINS.has(lower)) {
          errors.push(
            `CSP contém origem de rede não permitida: '${token}' (permitido apenas 'self', data:, blob:, ipc: e http://ipc.localhost).`,
          );
        }
      }
    }
  }
}

function checkCapabilities(rootDir, errors) {
  const capPath = path.join(
    rootDir,
    "src-tauri",
    "capabilities",
    "default.json",
  );
  if (!fs.existsSync(capPath)) {
    errors.push("src-tauri/capabilities/default.json não encontrado.");
    return;
  }

  let cap;
  try {
    cap = JSON.parse(fs.readFileSync(capPath, "utf-8"));
  } catch (err) {
    errors.push(`Falha ao analisar capabilities/default.json: ${String(err)}`);
    return;
  }

  const perms = cap?.permissions;
  const isExact =
    Array.isArray(perms) && perms.length === 1 && perms[0] === "core:default";
  if (!isExact) {
    errors.push(
      `src-tauri/capabilities/default.json deve conter exatamente ["core:default"], encontrado: ${JSON.stringify(perms)}.`,
    );
  }
}

function checkCargoDependencies(rootDir, errors) {
  const cargoFiles = [];
  const tauriCargo = path.join(rootDir, "src-tauri", "Cargo.toml");
  if (fs.existsSync(tauriCargo)) {
    cargoFiles.push(tauriCargo);
  }
  const cratesDir = path.join(rootDir, "crates");
  if (fs.existsSync(cratesDir)) {
    for (const entry of fs.readdirSync(cratesDir, { withFileTypes: true })) {
      if (entry.isDirectory()) {
        const crateCargo = path.join(cratesDir, entry.name, "Cargo.toml");
        if (fs.existsSync(crateCargo)) {
          cargoFiles.push(crateCargo);
        }
      }
    }
  }

  for (const cargoPath of cargoFiles) {
    const rel = path.relative(rootDir, cargoPath).replace(/\\/g, "/");
    const content = fs.readFileSync(cargoPath, "utf-8");
    const lines = content.split(/\r?\n/);
    let inDepsSection = false;
    for (const line of lines) {
      const trimmed = line.trim();
      if (trimmed.startsWith("#") || trimmed.length === 0) continue;
      if (trimmed.startsWith("[")) {
        inDepsSection = /dependencies\]/i.test(trimmed);
        continue;
      }
      if (!inDepsSection) continue;
      const keyMatch = trimmed.match(/^([a-zA-Z0-9_-]+)\s*=/);
      if (!keyMatch) continue;
      const depName = keyMatch[1].toLowerCase();
      if (FORBIDDEN_RUST_CRATES.includes(depName)) {
        errors.push(
          `Dependência Rust proibida (rede/updater/shell/http) encontrada em ${rel}: '${depName}'.`,
        );
      }
    }
  }
}

function checkPackageJsonDependencies(rootDir, errors) {
  const pkgPath = path.join(rootDir, "package.json");
  if (!fs.existsSync(pkgPath)) {
    errors.push("package.json não encontrado.");
    return;
  }

  let pkg;
  try {
    pkg = JSON.parse(fs.readFileSync(pkgPath, "utf-8"));
  } catch (err) {
    errors.push(`Falha ao analisar package.json: ${String(err)}`);
    return;
  }

  for (const section of [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
  ]) {
    const deps = pkg?.[section];
    if (!deps || typeof deps !== "object") continue;
    for (const depName of Object.keys(deps)) {
      if (FORBIDDEN_NPM_PACKAGES.includes(depName)) {
        errors.push(
          `Pacote NPM proibido (rede/updater/shell/http) encontrado em package.json (${section}): '${depName}'.`,
        );
      }
    }
  }
}

function checkBuildUrls(rootDir, errors) {
  const buildDir = path.join(rootDir, "build");
  if (!fs.existsSync(buildDir)) {
    errors.push(
      "Diretório build/ não encontrado. Execute 'pnpm build' antes de rodar check-offline.",
    );
    return;
  }

  const files = walkFiles(buildDir, (_full, name) =>
    /\.(js|mjs|cjs|html|css|json)$/i.test(name),
  );

  const urlRegex = /https?:\/\/[^\s"'`<>)}\]\\+,;]+/gi;

  for (const filePath of files) {
    const rel = path.relative(rootDir, filePath).replace(/\\/g, "/");
    const content = fs.readFileSync(filePath, "utf-8");
    const matches = content.match(urlRegex);
    if (!matches) continue;

    for (const rawUrl of matches) {
      const cleaned = rawUrl.replace(/[.)'",;]+$/, "");
      const isAllowed =
        BUILD_URL_ALLOWLIST.includes(cleaned) ||
        BUILD_URL_PREFIX_ALLOWLIST.some((prefix) => cleaned.startsWith(prefix));
      if (!isAllowed) {
        errors.push(
          `URL externa não autorizada encontrada no build de produção (${rel}): ${cleaned}`,
        );
      }
    }
  }
}

function isExcludedSourceFile(rootDir, fullPath) {
  const rel = path.relative(rootDir, fullPath).replace(/\\/g, "/");
  if (rel.startsWith("src/test/")) return true;
  if (/\.(spec|test)\.(ts|js)$/i.test(rel)) return true;
  const base = path.basename(rel);
  if (/^mock-.*\.(ts|js)$/i.test(base)) return true;
  return false;
}

function checkSourceNetworkApis(rootDir, errors) {
  const srcDir = path.join(rootDir, "src");
  if (!fs.existsSync(srcDir)) {
    errors.push("Diretório src/ não encontrado.");
    return;
  }

  const files = walkFiles(
    srcDir,
    (full, name) =>
      /\.(ts|js|svelte)$/i.test(name) && !isExcludedSourceFile(rootDir, full),
  );

  for (const filePath of files) {
    const rel = path.relative(rootDir, filePath).replace(/\\/g, "/");
    const raw = fs.readFileSync(filePath, "utf-8");
    const cleaned = stripJsComments(raw);
    for (const rule of FORBIDDEN_SRC_APIS) {
      if (rule.regex.test(cleaned)) {
        errors.push(
          `API de rede proibida ('${rule.label}') encontrada no código-fonte de produção: ${rel}`,
        );
      }
    }
  }
}

export function checkOffline(rootDir = process.cwd()) {
  const errors = [];
  checkCsp(rootDir, errors);
  checkCapabilities(rootDir, errors);
  checkCargoDependencies(rootDir, errors);
  checkPackageJsonDependencies(rootDir, errors);
  checkBuildUrls(rootDir, errors);
  checkSourceNetworkApis(rootDir, errors);

  return {
    passed: errors.length === 0,
    errors,
  };
}

const isDirectRun =
  process.argv[1] &&
  path.resolve(process.argv[1]) ===
    path.resolve(fileURLToPath(import.meta.url));

if (isDirectRun) {
  const result = checkOffline(process.cwd());
  if (!result.passed) {
    console.error(
      `FALHA em check-offline (${result.errors.length} violação(ões)):`,
    );
    for (const err of result.errors) {
      console.error(`  - ${err}`);
    }
    process.exit(1);
  }
  console.log(
    "OK: Verificação offline aprovada (CSP, dependências, capabilities, código-fonte e build sem rede).",
  );
  process.exit(0);
}
