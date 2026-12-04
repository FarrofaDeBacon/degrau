#!/usr/bin/env node
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { checkOffline } from "./check-offline.js";

function writeFile(root, relPath, content) {
  const full = path.join(root, relPath);
  fs.mkdirSync(path.dirname(full), { recursive: true });
  fs.writeFileSync(full, content, "utf-8");
}

function createCleanFixture(root) {
  writeFile(
    root,
    "src-tauri/tauri.conf.json",
    JSON.stringify(
      {
        app: {
          security: {
            csp: "default-src 'self'; script-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; style-src 'self'; style-src-attr 'unsafe-inline'",
          },
        },
      },
      null,
      2,
    ),
  );
  writeFile(
    root,
    "src-tauri/capabilities/default.json",
    JSON.stringify({ permissions: ["core:default"] }, null, 2),
  );
  writeFile(
    root,
    "src-tauri/Cargo.toml",
    `[package]\nname = "degrau-app"\nversion = "0.7.0"\n\n[dependencies]\ntauri = "2"\ntauri-plugin-dialog = "2"\n`,
  );
  writeFile(
    root,
    "crates/core/Cargo.toml",
    `[package]\nname = "degrau-core"\nversion = "0.7.0"\n\n[dependencies]\nserde = "1.0"\n`,
  );
  writeFile(
    root,
    "package.json",
    JSON.stringify(
      {
        name: "degrau",
        version: "0.7.0",
        devDependencies: { "@tauri-apps/api": "^2.2.0", svelte: "^5.22.0" },
      },
      null,
      2,
    ),
  );
  writeFile(
    root,
    "build/index.html",
    `<!doctype html><html><body><svg xmlns="http://www.w3.org/2000/svg"></svg></body></html>`,
  );
  writeFile(
    root,
    "src/routes/+page.svelte",
    `<script lang="ts">export const title = "Degrau";</script><h1>{title}</h1>`,
  );
  writeFile(
    root,
    "src/routes/page.spec.ts",
    `// Testes podem usar fetch simulado sem violar o código de produção\nconst f = () => fetch("/local");\n`,
  );
}

function withScenario(name, mutate, expectPass) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "degrau-offline-test-"));
  try {
    createCleanFixture(dir);
    mutate(dir);
    const res = checkOffline(dir);
    if (res.passed !== expectPass) {
      throw new Error(
        `Cenário '${name}' retornou passed=${res.passed}, esperado=${expectPass}. Erros: ${res.errors.join(" | ")}`,
      );
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

// 1. Cenário limpo (com namespace SVG da allowlist e fetch em *.spec.ts) -> PASSA
withScenario("cenario-limpo", () => {}, true);

// 2. CSP com https externo -> FALHA
withScenario(
  "csp-com-https-externo",
  (dir) => {
    writeFile(
      dir,
      "src-tauri/tauri.conf.json",
      JSON.stringify({
        app: {
          security: {
            csp: "default-src 'self'; connect-src 'self' https://telemetry.example.com",
          },
        },
      }),
    );
  },
  false,
);

// 3. Plugin HTTP no Cargo.toml -> FALHA
withScenario(
  "plugin-http-cargo",
  (dir) => {
    writeFile(
      dir,
      "src-tauri/Cargo.toml",
      `[package]\nname = "degrau-app"\nversion = "0.7.0"\n\n[dependencies]\ntauri-plugin-http = "2"\n`,
    );
  },
  false,
);

// 4. Plugin updater no package.json -> FALHA
withScenario(
  "plugin-updater-npm",
  (dir) => {
    writeFile(
      dir,
      "package.json",
      JSON.stringify({
        name: "degrau",
        version: "0.7.0",
        dependencies: { "@tauri-apps/plugin-updater": "^2.0.0" },
      }),
    );
  },
  false,
);

// 5. Capabilities fora de ["core:default"] -> FALHA
withScenario(
  "capabilities-extras",
  (dir) => {
    writeFile(
      dir,
      "src-tauri/capabilities/default.json",
      JSON.stringify({ permissions: ["core:default", "dialog:default"] }),
    );
  },
  false,
);

// 6. URL externa no bundle build/ -> FALHA
withScenario(
  "url-externa-no-bundle",
  (dir) => {
    writeFile(
      dir,
      "build/app.js",
      `const endpoint = "https://cdn.example.org/font.woff2"; console.log(endpoint);`,
    );
  },
  false,
);

// 7. Uso de fetch( no código-fonte src/ -> FALHA
withScenario(
  "fetch-no-src",
  (dir) => {
    writeFile(
      dir,
      "src/lib/net.ts",
      `export async function ping() { return fetch("http://localhost:8080"); }\n`,
    );
  },
  false,
);

// 8. Uso de WebSocket / XMLHttpRequest / sendBeacon em src/ -> FALHA
withScenario(
  "websocket-no-src",
  (dir) => {
    writeFile(
      dir,
      "src/lib/ws.ts",
      `export function connect() { return new WebSocket("ws://127.0.0.1"); }\n`,
    );
  },
  false,
);

console.log("OK: Todos os 8 cenários de autoteste de check-offline passaram.");
