#!/usr/bin/env node
/**
 * Sonda real de exportação de PDF no motor WebView2 (Windows, canal de teste apenas — ADR-0018).
 *
 * Inicia D:\degrau-teste\degrau-app.exe com:
 * - DEGRAU_DATA_DIR temporário isolado (nunca %APPDATA%\com.degrau.desktop)
 * - DEGRAU_PDF_EXPORT_DIR temporário (override aceito SOMENTE no canal teste)
 * - WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"
 *   (variável de ambiente apenas — nunca em tauri.conf.json nem em prod)
 *
 * Conecta via chromium.connectOverCDP, cria aluno e folhas pelo backend real do app,
 * invoca o comando Rust `export_worksheet_pdfs` (WebView2 PrintToPdf) para:
 *   1. Folha de treino (`Soma_Nivel01_F-0001.pdf`, 1 página A4)
 *   2. Gabarito separado (`Soma_Nivel01_F-0001_Gabarito.pdf`, 1 página A4)
 *   3. Folha de nivelamento (`Nivelamento_Soma_F-0002.pdf`, 2 páginas A4)
 * e valida: nomes exatos, cabeçalho `%PDF-`, MediaBox A4 (595,28 × 841,89 pt ± 1 pt),
 * número de páginas e ausência de `"tauri.localhost"` e cabeçalho/rodapé de navegador
 * nos streams descomprimidos do PDF.
 */
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import zlib from "node:zlib";
import { chromium } from "@playwright/test";

const A4_WIDTH_PT = 595.28;
const A4_HEIGHT_PT = 841.89;
const DEBUG_PORT = Number(process.env.DEGRAU_PROBE_PORT ?? "9222");
const EXE_PATH =
  process.env.DEGRAU_TEST_EXE ?? "D:\\degrau-teste\\degrau-app.exe";

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function fetchJsonLocal(url) {
  return new Promise((resolve, reject) => {
    const req = http.get(url, (res) => {
      let body = "";
      res.setEncoding("utf-8");
      res.on("data", (chunk) => {
        body += chunk;
      });
      res.on("end", () => {
        if (res.statusCode !== 200) {
          reject(new Error(`HTTP ${res.statusCode} em ${url}`));
          return;
        }
        try {
          resolve(JSON.parse(body));
        } catch (err) {
          reject(err);
        }
      });
    });
    req.on("error", reject);
    req.setTimeout(1500, () => {
      req.destroy(new Error("timeout"));
    });
  });
}

async function waitForCdp(port, timeoutMs = 25_000) {
  const deadline = Date.now() + timeoutMs;
  const url = `http://127.0.0.1:${port}/json/version`;
  let lastErr = null;
  while (Date.now() < deadline) {
    try {
      const info = await fetchJsonLocal(url);
      if (info && info.webSocketDebuggerUrl) {
        return info;
      }
    } catch (err) {
      lastErr = err;
    }
    await sleep(300);
  }
  throw new Error(
    `WebView2 CDP não respondeu em ${url} após ${timeoutMs}ms: ${String(lastErr)}`,
  );
}

function countPdfPages(buffer) {
  const raw = buffer.toString("latin1");
  const matches = raw.match(/\/Type\s*\/Page\b(?!s)/g);
  return matches ? matches.length : 0;
}

function extractPdfMediaBoxes(buffer) {
  const raw = buffer.toString("latin1");
  const regex =
    /\/MediaBox\s*\[\s*([\d.]+)\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)\s*\]/g;
  const boxes = [];
  let m;
  while ((m = regex.exec(raw)) !== null) {
    const x1 = Number.parseFloat(m[1]);
    const y1 = Number.parseFloat(m[2]);
    const x2 = Number.parseFloat(m[3]);
    const y2 = Number.parseFloat(m[4]);
    boxes.push({
      width: Number((x2 - x1).toFixed(2)),
      height: Number((y2 - y1).toFixed(2)),
    });
  }
  return boxes;
}

/**
 * Extrai todo texto bruto + conteúdo descomprimido de streams FlateDecode do PDF
 * para conferir ausência de URL (`tauri.localhost`) e cabeçalho/rodapé do navegador.
 */
function extractSearchablePdfText(buffer) {
  const raw = buffer.toString("latin1");
  const chunks = [raw];
  const streamToken = Buffer.from("stream");
  const endstreamToken = Buffer.from("endstream");

  let cursor = 0;
  while (cursor < buffer.length) {
    const startIdx = buffer.indexOf(streamToken, cursor);
    if (startIdx === -1) break;
    let dataStart = startIdx + streamToken.length;
    if (buffer[dataStart] === 0x0d && buffer[dataStart + 1] === 0x0a) {
      dataStart += 2;
    } else if (buffer[dataStart] === 0x0a) {
      dataStart += 1;
    } else {
      cursor = dataStart;
      continue;
    }
    const endIdx = buffer.indexOf(endstreamToken, dataStart);
    if (endIdx === -1) break;
    let dataEnd = endIdx;
    while (
      dataEnd > dataStart &&
      (buffer[dataEnd - 1] === 0x0a || buffer[dataEnd - 1] === 0x0d)
    ) {
      dataEnd -= 1;
    }
    const slice = buffer.subarray(dataStart, dataEnd);
    try {
      const inflated = zlib.inflateSync(slice);
      chunks.push(inflated.toString("latin1"));
    } catch {
      // Nem todo stream usa FlateDecode; ignora streams não comprimidos/fontes
    }
    cursor = endIdx + endstreamToken.length;
  }

  return chunks.join("\n");
}

function validatePdfFile(filePath, expectedPages) {
  if (!fs.existsSync(filePath)) {
    throw new Error(`Arquivo PDF não encontrado: ${filePath}`);
  }
  const buf = fs.readFileSync(filePath);
  const header = buf.subarray(0, 5).toString("ascii");
  if (header !== "%PDF-") {
    throw new Error(
      `Cabeçalho inválido em ${filePath}: ${JSON.stringify(header)}`,
    );
  }

  const pages = countPdfPages(buf);
  if (pages !== expectedPages) {
    throw new Error(
      `${path.basename(filePath)}: esperava ${expectedPages} página(s), obteve ${pages}`,
    );
  }

  const boxes = extractPdfMediaBoxes(buf);
  if (boxes.length === 0) {
    throw new Error(`${path.basename(filePath)}: MediaBox não encontrado`);
  }
  for (const box of boxes) {
    if (
      Math.abs(box.width - A4_WIDTH_PT) > 1.0 ||
      Math.abs(box.height - A4_HEIGHT_PT) > 1.0
    ) {
      throw new Error(
        `${path.basename(filePath)}: MediaBox ${box.width}×${box.height}pt fora de A4 (${A4_WIDTH_PT}×${A4_HEIGHT_PT}pt ± 1pt)`,
      );
    }
  }

  const searchable = extractSearchablePdfText(buf);
  if (/tauri\.localhost/i.test(searchable)) {
    throw new Error(
      `${path.basename(filePath)}: encontrou URL 'tauri.localhost' no PDF`,
    );
  }
  if (/http:\/\/localhost/i.test(searchable)) {
    throw new Error(
      `${path.basename(filePath)}: encontrou 'http://localhost' no PDF`,
    );
  }
  // Formato típico de data/hora de cabeçalho do Chromium/WebView2 (ex.: "12/18/26, 2:30 PM" ou "18/12/2026, 14:30")
  if (
    /\b\d{1,2}\/\d{1,2}\/\d{2,4},\s*\d{1,2}:\d{2}(\s*[AP]M)?\b/i.test(
      searchable,
    )
  ) {
    throw new Error(
      `${path.basename(filePath)}: encontrou data/hora de cabeçalho de navegador no PDF`,
    );
  }

  return {
    fileName: path.basename(filePath),
    sizeBytes: buf.length,
    pages,
    mediaBox: boxes[0],
  };
}

async function main() {
  if (process.platform !== "win32") {
    throw new Error("scripts/pdf-export-probe.mjs só executa no Windows.");
  }
  if (!fs.existsSync(EXE_PATH)) {
    throw new Error(`Executável de teste não encontrado em ${EXE_PATH}.`);
  }

  const tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), "degrau-pdf-probe-"));
  const dataDir = path.join(tempRoot, "data");
  const webviewDir = path.join(tempRoot, "webview2");
  const exportDir = path.join(tempRoot, "pdfs");
  fs.mkdirSync(dataDir, { recursive: true });
  fs.mkdirSync(webviewDir, { recursive: true });
  fs.mkdirSync(exportDir, { recursive: true });

  const child = spawn(EXE_PATH, [], {
    env: {
      ...process.env,
      DEGRAU_DATA_DIR: dataDir,
      DEGRAU_PDF_EXPORT_DIR: exportDir,
      WEBVIEW2_USER_DATA_FOLDER: webviewDir,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${DEBUG_PORT}`,
    },
    stdio: "ignore",
    detached: false,
  });

  let browser = null;
  try {
    const versionInfo = await waitForCdp(DEBUG_PORT);
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${DEBUG_PORT}`);

    let page = null;
    for (let i = 0; i < 40; i += 1) {
      for (const ctx of browser.contexts()) {
        for (const p of ctx.pages()) {
          if (p.url().includes("tauri.localhost")) {
            page = p;
            break;
          }
        }
        if (page) break;
      }
      if (page) break;
      await sleep(250);
    }
    if (!page) {
      throw new Error(
        "Página principal tauri.localhost não encontrada via CDP.",
      );
    }

    await page.waitForFunction(
      () =>
        typeof window !== "undefined" &&
        "__TAURI_INTERNALS__" in window &&
        typeof window.__TAURI_INTERNALS__.invoke === "function",
      { timeout: 20_000 },
    );

    const probeResult = await page.evaluate(async () => {
      const invoke = window.__TAURI_INTERNALS__.invoke;
      const student = await invoke("create_student", {
        payload: { name: "SondaPDF", birth_year: 2016 },
      });
      await invoke("set_current_student", {
        payload: { student_id: student.id },
      });

      const practiceList = await invoke("create_worksheets", {
        payload: {
          student_id: student.id,
          track: "addition",
          stage_id: "addition.01",
          count: 1,
        },
      });
      const placementWs = await invoke("create_placement_worksheet", {
        payload: {
          student_id: student.id,
          track: "addition",
        },
      });

      const expPractice = await invoke("export_worksheet_pdfs", {
        payload: {
          worksheet_ids: [practiceList[0].worksheet_id],
          kind: "sheet",
        },
      });
      const expKey = await invoke("export_worksheet_pdfs", {
        payload: {
          worksheet_ids: [practiceList[0].worksheet_id],
          kind: "answer_key",
        },
      });
      const expPlacement = await invoke("export_worksheet_pdfs", {
        payload: {
          worksheet_ids: [placementWs.worksheet_id],
          kind: "sheet",
        },
      });

      return {
        practiceCode: practiceList[0].short_code,
        placementCode: placementWs.short_code,
        expPractice,
        expKey,
        expPlacement,
      };
    });

    const expectedPracticeName = `Soma_Nivel01_${probeResult.practiceCode}.pdf`;
    const expectedKeyName = `Soma_Nivel01_${probeResult.practiceCode}_Gabarito.pdf`;
    const expectedPlacementName = `Nivelamento_Soma_${probeResult.placementCode}.pdf`;

    if (
      probeResult.expPractice?.files?.[0]?.file_name !== expectedPracticeName
    ) {
      throw new Error(
        `Nome inesperado para treino: ${JSON.stringify(probeResult.expPractice)}`,
      );
    }
    if (probeResult.expKey?.files?.[0]?.file_name !== expectedKeyName) {
      throw new Error(
        `Nome inesperado para gabarito: ${JSON.stringify(probeResult.expKey)}`,
      );
    }
    if (
      probeResult.expPlacement?.files?.[0]?.file_name !== expectedPlacementName
    ) {
      throw new Error(
        `Nome inesperado para nivelamento: ${JSON.stringify(probeResult.expPlacement)}`,
      );
    }

    const checks = [
      validatePdfFile(path.join(exportDir, expectedPracticeName), 1),
      validatePdfFile(path.join(exportDir, expectedKeyName), 1),
      validatePdfFile(path.join(exportDir, expectedPlacementName), 2),
    ];

    console.log(
      JSON.stringify(
        {
          ok: true,
          browser: versionInfo.Browser,
          exePath: EXE_PATH,
          checks,
        },
        null,
        2,
      ),
    );
  } finally {
    if (browser) {
      await browser.close().catch(() => {});
    }
    if (child.pid) {
      spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], {
        stdio: "ignore",
      });
    }
    await sleep(500);
    fs.rmSync(tempRoot, { recursive: true, force: true });
  }
}

main().catch((err) => {
  console.error("FALHA NA SONDA DE EXPORTAÇÃO PDF:", err);
  process.exit(1);
});
