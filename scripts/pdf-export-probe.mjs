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
 * Conecta via chromium.connectOverCDP e valida no WebView2 real:
 * 1. Sete tipos de PDF:
 *    - Treino em linha (`addition.01`, 1 pág. A4)
 *    - Treino armada (`addition.06`, 1 pág. A4)
 *    - Treino chave de divisão (`division.03`, 1 pág. A4)
 *    - Frações (`fractions.05`, 1 pág. A4)
 *    - Potências e raízes (`powers.12`, 1 pág. A4 — valida fontes embutidas + glifo √)
 *    - Nivelamento (`addition`, 2 págs. A4)
 *    - Gabarito separado (`addition.06`, 1 pág. A4)
 * 2. Cabeçalho `%PDF-`, MediaBox A4 (595,28 × 841,89 pt ± 1 pt), nº de páginas,
 *    texto extraível via decodificação ToUnicode CMap, fontes embutidas,
 *    ausência de `"tauri.localhost"` e de data/hora do navegador.
 * 3. Folha do aluno nunca contém respostas do gabarito (nem "Gabarito").
 * 4. Exportação de 5 folhas seguidas sem vazamento de janelas/targets nem de
 *    processos `msedgewebview2` (contagem antes e depois).
 * 5. Zero requisições de rede externas.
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

function countProbeWebViewProcesses(webviewDir) {
  const escaped = webviewDir.replace(/'/g, "''");
  const psCmd = `(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -and $_.CommandLine.IndexOf('${escaped}', [System.StringComparison]::OrdinalIgnoreCase) -ge 0 } | Measure-Object).Count`;
  const res = spawnSync("powershell.exe", ["-NoProfile", "-Command", psCmd], {
    encoding: "utf-8",
  });
  const parsed = Number.parseInt((res.stdout ?? "").trim(), 10);
  return Number.isFinite(parsed) ? parsed : -1;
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

function extractEmbeddedFonts(buffer) {
  const raw = buffer.toString("latin1");
  const fonts = new Set();
  const regex = /\/BaseFont\s*\/([^\s/[\]()<>]+)/g;
  let m;
  while ((m = regex.exec(raw)) !== null) {
    fonts.add(m[1]);
  }
  return Array.from(fonts).sort();
}

function inflateAllPdfStreams(buffer) {
  const streams = [];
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
      streams.push(inflated.toString("latin1"));
    } catch {
      // Ignora streams de fontes binárias/não-FlateDecode
    }
    cursor = endIdx + endstreamToken.length;
  }
  return streams;
}

function hexToUtf16String(hex) {
  let out = "";
  for (let i = 0; i + 3 < hex.length; i += 4) {
    const code = Number.parseInt(hex.slice(i, i + 4), 16);
    if (Number.isFinite(code)) {
      out += String.fromCharCode(code);
    }
  }
  return out;
}

/**
 * Decodifica ToUnicode CMaps e operadores Tj/TJ de PDFs gerados pelo Skia/Chromium
 * para extrair o texto real legível (UTF-8) de cada página.
 */
function extractPdfReadableText(buffer) {
  const raw = buffer.toString("latin1");
  const streams = inflateAllPdfStreams(buffer);

  // Mapeia cada objeto `N 0 obj ... /ToUnicode M 0 R` e associa aos nomes de fonte `/F1 -> cmap`
  const objStreams = new Map();
  const objRegex = /(\d+)\s+0\s+obj\b([\s\S]*?)endobj/g;
  let objMatch;
  while ((objMatch = objRegex.exec(raw)) !== null) {
    const objId = objMatch[1];
    const body = objMatch[2];
    const streamIdx = body.indexOf("stream");
    if (streamIdx !== -1) {
      let dataStart = streamIdx + 6;
      if (body[dataStart] === "\r" && body[dataStart + 1] === "\n") {
        dataStart += 2;
      } else if (body[dataStart] === "\n") {
        dataStart += 1;
      }
      const endIdx = body.indexOf("endstream", dataStart);
      if (endIdx !== -1) {
        let dataEnd = endIdx;
        while (
          dataEnd > dataStart &&
          (body[dataEnd - 1] === "\n" || body[dataEnd - 1] === "\r")
        ) {
          dataEnd -= 1;
        }
        const rawSlice = Buffer.from(body.slice(dataStart, dataEnd), "latin1");
        try {
          objStreams.set(objId, zlib.inflateSync(rawSlice).toString("latin1"));
        } catch {
          objStreams.set(objId, rawSlice.toString("latin1"));
        }
      }
    }
  }

  function parseCmap(cmapText) {
    const map = new Map();
    const bfcharBlocks = cmapText.matchAll(/beginbfchar([\s\S]*?)endbfchar/g);
    for (const block of bfcharBlocks) {
      for (const line of block[1].matchAll(
        /<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>/g,
      )) {
        map.set(line[1].toUpperCase(), hexToUtf16String(line[2]));
      }
    }
    const bfrangeBlocks = cmapText.matchAll(
      /beginbfrange([\s\S]*?)endbfrange/g,
    );
    for (const block of bfrangeBlocks) {
      // Forma 1: <lo> <hi> <targetStart>
      for (const line of block[1].matchAll(
        /<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>/g,
      )) {
        const start = Number.parseInt(line[1], 16);
        const end = Number.parseInt(line[2], 16);
        const targetStart = Number.parseInt(line[3], 16);
        const width = line[1].length;
        for (let code = start; code <= end; code += 1) {
          const key = code.toString(16).toUpperCase().padStart(width, "0");
          const ch = String.fromCodePoint(targetStart + (code - start));
          map.set(key, ch);
        }
      }
      // Forma 2: <lo> <hi> [ <u1> <u2> ... ]
      for (const line of block[1].matchAll(
        /<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*\[([^\]]+)\]/g,
      )) {
        const start = Number.parseInt(line[1], 16);
        const end = Number.parseInt(line[2], 16);
        const width = line[1].length;
        const targets = [...line[3].matchAll(/<([0-9A-Fa-f]+)>/g)].map(
          (m) => m[1],
        );
        for (let code = start; code <= end; code += 1) {
          const idx = code - start;
          if (idx < targets.length) {
            const key = code.toString(16).toUpperCase().padStart(width, "0");
            map.set(key, hexToUtf16String(targets[idx]));
          }
        }
      }
    }
    return map;
  }

  // Descobre objetos de fonte -> ToUnicode CMap
  const fontObjToCmap = new Map();
  for (const m of raw.matchAll(/(\d+)\s+0\s+obj\b([\s\S]*?)endobj/g)) {
    const objId = m[1];
    const body = m[2];
    const toUni = body.match(/\/ToUnicode\s+(\d+)\s+0\s+R/);
    if (toUni && objStreams.has(toUni[1])) {
      fontObjToCmap.set(objId, parseCmap(objStreams.get(toUni[1])));
    }
  }

  // Descobre nomes locais de fonte (/F1, /F4, /f-0-0...) -> CMap
  const fontNameToCmap = new Map();
  for (const m of raw.matchAll(
    /\/([A-Za-z][A-Za-z0-9_.-]*)\s+(\d+)\s+0\s+R/g,
  )) {
    const fontName = m[1];
    const objId = m[2];
    if (fontObjToCmap.has(objId)) {
      fontNameToCmap.set(fontName, fontObjToCmap.get(objId));
    }
  }

  // Decodifica operadores BT ... ET dos streams de conteúdo
  const decodedParts = [];
  for (const stream of streams) {
    if (!stream.includes("BT") || !stream.includes("ET")) continue;
    let currentCmap = null;
    const tokenRegex =
      /\/([A-Za-z][A-Za-z0-9_.-]*)\s+[\d.]+\s+Tf|<([0-9A-Fa-f]+)>|\(([^()]*(?:\\.[^()]*)*)\)|ET/g;
    let tok;
    while ((tok = tokenRegex.exec(stream)) !== null) {
      if (tok[1]) {
        currentCmap = fontNameToCmap.get(tok[1]) ?? null;
      } else if (tok[2]) {
        const hex = tok[2].toUpperCase();
        if (currentCmap && hex.length >= 4 && hex.length % 4 === 0) {
          let chunk = "";
          for (let i = 0; i < hex.length; i += 4) {
            const k = hex.slice(i, i + 4);
            chunk += currentCmap.get(k) ?? "";
          }
          if (chunk) decodedParts.push(chunk);
        } else if (currentCmap && hex.length >= 2 && hex.length % 2 === 0) {
          let chunk = "";
          for (let i = 0; i < hex.length; i += 2) {
            const k = hex.slice(i, i + 2);
            chunk += currentCmap.get(k) ?? "";
          }
          if (chunk) decodedParts.push(chunk);
        }
      } else if (tok[3]) {
        decodedParts.push(tok[3].replace(/\\([()\\])/g, "$1"));
      } else if (tok[0] === "ET") {
        decodedParts.push("\n");
      }
    }
  }

  const decodedText = decodedParts.join("");
  const rawSearchable = [raw, ...streams, decodedText].join("\n");
  return { decodedText, rawSearchable };
}

function validatePdfFile(filePath, expectedPages, opts = {}) {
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

  const fonts = extractEmbeddedFonts(buf);
  if (fonts.length === 0) {
    throw new Error(
      `${path.basename(filePath)}: nenhuma fonte embutida encontrada`,
    );
  }

  const { decodedText, rawSearchable } = extractPdfReadableText(buf);
  if (decodedText.trim().length < 20) {
    throw new Error(
      `${path.basename(filePath)}: texto extraível vazio ou muito curto (${decodedText.trim().length} chars)`,
    );
  }
  if (/tauri\.localhost/i.test(rawSearchable)) {
    throw new Error(
      `${path.basename(filePath)}: encontrou URL 'tauri.localhost' no PDF`,
    );
  }
  if (/http:\/\/localhost/i.test(rawSearchable)) {
    throw new Error(
      `${path.basename(filePath)}: encontrou 'http://localhost' no PDF`,
    );
  }
  if (
    /\b\d{1,2}\/\d{1,2}\/\d{2,4},\s*\d{1,2}:\d{2}(\s*[AP]M)?\b/i.test(
      rawSearchable,
    )
  ) {
    throw new Error(
      `${path.basename(filePath)}: encontrou data/hora de cabeçalho de navegador no PDF`,
    );
  }

  for (const mustContain of opts.mustContain ?? []) {
    if (!decodedText.includes(mustContain)) {
      throw new Error(
        `${path.basename(filePath)}: texto extraível não contém ${JSON.stringify(mustContain)} (amostra: ${JSON.stringify(decodedText.slice(0, 240))})`,
      );
    }
  }
  for (const mustNotContain of opts.mustNotContain ?? []) {
    if (decodedText.includes(mustNotContain)) {
      throw new Error(
        `${path.basename(filePath)}: texto extraível contém trecho proibido ${JSON.stringify(mustNotContain)}`,
      );
    }
  }
  for (const fontSubstr of opts.mustEmbedFontMatching ?? []) {
    if (!fonts.some((f) => f.includes(fontSubstr))) {
      throw new Error(
        `${path.basename(filePath)}: fonte embutida contendo ${JSON.stringify(fontSubstr)} não encontrada em ${JSON.stringify(fonts)}`,
      );
    }
  }

  return {
    fileName: path.basename(filePath),
    sizeBytes: buf.length,
    pages,
    mediaBox: boxes[0],
    extractedChars: decodedText.trim().length,
    embeddedFonts: fonts,
    hasSqrtGlyph: decodedText.includes("√"),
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

    const externalRequests = [];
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

    page.on("request", (req) => {
      const url = req.url();
      if (
        !url.startsWith("http://tauri.localhost") &&
        !url.startsWith("https://tauri.localhost") &&
        !url.startsWith("http://ipc.localhost") &&
        !url.startsWith("ipc:") &&
        !url.startsWith("data:") &&
        !url.startsWith("blob:")
      ) {
        externalRequests.push(url);
      }
    });

    await page.waitForFunction(
      () =>
        typeof window !== "undefined" &&
        "__TAURI_INTERNALS__" in window &&
        typeof window.__TAURI_INTERNALS__.invoke === "function",
      { timeout: 20_000 },
    );

    // Prepara aluno, libera frações e potências pelo painel real e cria as 6 folhas-base
    const setupData = await page.evaluate(async () => {
      const invoke = window.__TAURI_INTERNALS__.invoke;
      const student = await invoke("create_student", {
        payload: { name: "SondaPDF", birth_year: 2016 },
      });
      await invoke("set_current_student", {
        payload: { student_id: student.id },
      });
      await invoke("setup_parent_pin", {
        payload: { pin: "2468", pin_confirm: "2468" },
      });
      const unlocked = await invoke("unlock_parent_panel", {
        payload: { pin: "2468" },
      });
      for (const track of ["fractions", "powers"]) {
        await invoke("set_track_unlocked", {
          payload: {
            token: unlocked.token,
            student_id: student.id,
            track,
            unlocked: true,
          },
        });
      }

      const [wsHorizontal] = await invoke("create_worksheets", {
        payload: {
          student_id: student.id,
          track: "addition",
          stage_id: "addition.01",
          count: 1,
        },
      });
      const [wsStacked] = await invoke("create_worksheets", {
        payload: {
          student_id: student.id,
          track: "addition",
          stage_id: "addition.09",
          count: 1,
        },
      });
      const [wsDivision] = await invoke("create_worksheets", {
        payload: {
          student_id: student.id,
          track: "division",
          stage_id: "division.03",
          count: 1,
        },
      });
      const [wsFractions] = await invoke("create_worksheets", {
        payload: {
          student_id: student.id,
          track: "fractions",
          stage_id: "fractions.05",
          count: 1,
        },
      });
      const [wsPowers] = await invoke("create_worksheets", {
        payload: {
          student_id: student.id,
          track: "powers",
          stage_id: "powers.12",
          count: 1,
        },
      });
      const wsPlacement = await invoke("create_placement_worksheet", {
        payload: {
          student_id: student.id,
          track: "addition",
        },
      });

      const stackedPrint = await invoke("get_worksheet_for_print", {
        payload: { worksheet_id: wsStacked.worksheet_id },
      });
      const stackedKey = await invoke("get_answer_key", {
        payload: { worksheet_id: wsStacked.worksheet_id },
      });

      return {
        wsHorizontal,
        wsStacked,
        wsDivision,
        wsFractions,
        wsPowers,
        wsPlacement,
        stackedPrint,
        stackedKey,
      };
    });

    // Mede processos msedgewebview2 e targets CDP ANTES do lote de 5 folhas seguidas
    const targetsBefore = (
      await fetchJsonLocal(`http://127.0.0.1:${DEBUG_PORT}/json/list`)
    ).length;
    const webviewProcsBefore = countProbeWebViewProcesses(webviewDir);

    // Exporta 5 folhas seguidas (em linha, armada, chave, frações, potências) + nivelamento + gabarito
    const exportOutcome = await page.evaluate(async (data) => {
      const invoke = window.__TAURI_INTERNALS__.invoke;
      const fiveSheets = await invoke("export_worksheet_pdfs", {
        payload: {
          worksheet_ids: [
            data.wsHorizontal.worksheet_id,
            data.wsStacked.worksheet_id,
            data.wsDivision.worksheet_id,
            data.wsFractions.worksheet_id,
            data.wsPowers.worksheet_id,
          ],
          kind: "sheet",
        },
      });
      const placementExp = await invoke("export_worksheet_pdfs", {
        payload: {
          worksheet_ids: [data.wsPlacement.worksheet_id],
          kind: "sheet",
        },
      });
      const keyExp = await invoke("export_worksheet_pdfs", {
        payload: {
          worksheet_ids: [data.wsStacked.worksheet_id],
          kind: "answer_key",
        },
      });
      return { fiveSheets, placementExp, keyExp };
    }, setupData);

    // Aguarda limpeza de janelas/processos após as 7 exportações
    await sleep(2500);
    const targetsListAfter = await fetchJsonLocal(
      `http://127.0.0.1:${DEBUG_PORT}/json/list`,
    );
    const leakedExportTargets = targetsListAfter.filter((t) =>
      String(t.url ?? "").includes("/worksheets/pdf-render"),
    );
    const webviewProcsAfter = countProbeWebViewProcesses(webviewDir);

    if (leakedExportTargets.length > 0) {
      throw new Error(
        `Vazamento de janelas/targets pdf-render após 5 folhas: ${JSON.stringify(leakedExportTargets)}`,
      );
    }
    if (webviewProcsBefore > 0 && webviewProcsAfter > webviewProcsBefore + 1) {
      throw new Error(
        `Possível vazamento de processos msedgewebview2: antes=${webviewProcsBefore}, depois=${webviewProcsAfter}`,
      );
    }

    const expectedNames = {
      horizontal: `Soma_Nivel01_${setupData.wsHorizontal.short_code}.pdf`,
      stacked: `Soma_Nivel09_${setupData.wsStacked.short_code}.pdf`,
      division: `Divisao_Nivel03_${setupData.wsDivision.short_code}.pdf`,
      fractions: `Fracoes_Nivel05_${setupData.wsFractions.short_code}.pdf`,
      powers: `Potencias-e-Raizes_Nivel12_${setupData.wsPowers.short_code}.pdf`,
      placement: `Nivelamento_Soma_${setupData.wsPlacement.short_code}.pdf`,
      answerKey: `Soma_Nivel09_${setupData.wsStacked.short_code}_Gabarito.pdf`,
    };

    const gotFiveNames = (exportOutcome.fiveSheets?.files ?? []).map(
      (f) => f.file_name,
    );
    const expectedFiveNames = [
      expectedNames.horizontal,
      expectedNames.stacked,
      expectedNames.division,
      expectedNames.fractions,
      expectedNames.powers,
    ];
    if (JSON.stringify(gotFiveNames) !== JSON.stringify(expectedFiveNames)) {
      throw new Error(
        `Nomes do lote de 5 folhas divergem: esperado=${JSON.stringify(expectedFiveNames)} obtido=${JSON.stringify(gotFiveNames)}`,
      );
    }
    if (
      exportOutcome.placementExp?.files?.[0]?.file_name !==
      expectedNames.placement
    ) {
      throw new Error(
        `Nome inesperado para nivelamento: ${JSON.stringify(exportOutcome.placementExp)}`,
      );
    }
    if (
      exportOutcome.keyExp?.files?.[0]?.file_name !== expectedNames.answerKey
    ) {
      throw new Error(
        `Nome inesperado para gabarito: ${JSON.stringify(exportOutcome.keyExp)}`,
      );
    }

    // Identifica respostas distintivas da folha addition.09 (3-4 dígitos que não aparecem nos operandos nem no código)
    const stackedPromptNumbers = new Set();
    for (const q of setupData.stackedPrint.questions) {
      for (const num of String(q.prompt).match(/\d+/g) ?? []) {
        stackedPromptNumbers.add(num);
      }
    }
    const distinctiveAnswers = setupData.stackedKey.items
      .map((i) => String(i.expected_display))
      .filter((ans) => /^\d{3,4}$/.test(ans) && !stackedPromptNumbers.has(ans));

    if (distinctiveAnswers.length < 10) {
      throw new Error(
        `Esperava >= 10 respostas distintivas em addition.09, obteve ${distinctiveAnswers.length}`,
      );
    }

    const checks = [
      {
        kind: "treino-em-linha",
        ...validatePdfFile(path.join(exportDir, expectedNames.horizontal), 1, {
          mustContain: ["Degrau", setupData.wsHorizontal.short_code],
          mustNotContain: ["Gabarito"],
        }),
      },
      {
        kind: "treino-armada",
        ...validatePdfFile(path.join(exportDir, expectedNames.stacked), 1, {
          mustContain: ["Degrau", setupData.wsStacked.short_code],
          mustNotContain: ["Gabarito", ...distinctiveAnswers],
        }),
      },
      {
        kind: "treino-chave-divisao",
        ...validatePdfFile(path.join(exportDir, expectedNames.division), 1, {
          mustContain: ["Degrau", setupData.wsDivision.short_code, "resto"],
          mustNotContain: ["Gabarito"],
        }),
      },
      {
        kind: "treino-fracoes",
        ...validatePdfFile(path.join(exportDir, expectedNames.fractions), 1, {
          mustContain: ["Degrau", setupData.wsFractions.short_code],
          mustNotContain: ["Gabarito"],
        }),
      },
      {
        kind: "treino-potencias-raizes",
        ...validatePdfFile(path.join(exportDir, expectedNames.powers), 1, {
          mustContain: ["Degrau", setupData.wsPowers.short_code, "√"],
          mustNotContain: ["Gabarito"],
          mustEmbedFontMatching: ["DegrauMath"],
        }),
      },
      {
        kind: "nivelamento",
        ...validatePdfFile(path.join(exportDir, expectedNames.placement), 2, {
          mustContain: ["Degrau", setupData.wsPlacement.short_code],
          mustNotContain: ["Gabarito"],
        }),
      },
      {
        kind: "gabarito-separado",
        ...validatePdfFile(path.join(exportDir, expectedNames.answerKey), 1, {
          mustContain: [
            "Gabarito",
            setupData.wsStacked.short_code,
            distinctiveAnswers[0],
          ],
        }),
      },
    ];

    if (externalRequests.length > 0) {
      throw new Error(
        `Requisições externas detectadas durante a sonda: ${JSON.stringify(externalRequests)}`,
      );
    }

    console.log(
      JSON.stringify(
        {
          ok: true,
          browser: versionInfo.Browser,
          exePath: EXE_PATH,
          externalRequestsCount: externalRequests.length,
          distinctiveAnswersCheckedAbsentInStudentPdf:
            distinctiveAnswers.length,
          leakCheckFiveSheets: {
            targetsBefore,
            targetsAfter: targetsListAfter.length,
            leakedExportTargets: leakedExportTargets.length,
            webview2ProcessesBefore: webviewProcsBefore,
            webview2ProcessesAfter: webviewProcsAfter,
          },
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
