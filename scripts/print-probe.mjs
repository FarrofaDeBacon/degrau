#!/usr/bin/env node
/**
 * Sonda de impressão no motor real (WebView2 / Windows, canal de teste apenas).
 *
 * Inicia D:\degrau-teste\degrau-app.exe com DEGRAU_DATA_DIR temporário e
 * WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"
 * (somente por variável de ambiente — nunca em tauri.conf.json nem em prod),
 * conecta via chromium.connectOverCDP e valida em A4 retrato:
 * - Nivelamentos em linha: powers (3p), factors (2p), fractions (4p), percent (3p)
 * - Nivelamentos mistos: addition (2p), division (1p), decimals (4p)
 * - Treinos armados/chave: multiplication.07 (1p, 2×2 >= 28 mm) e division.03 (1p, chave + resto >= 22 mm)
 * Mede MediaBox A4 (595,28 × 841,89 pt ± 1 pt), número de páginas, estouro,
 * alinhamento (<= 0,5 px) e espaços mínimos via CDP Page.printToPDF.
 */
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { chromium } from "@playwright/test";

const A4_WIDTH_PT = 595.28;
const A4_HEIGHT_PT = 841.89;
const DEBUG_PORT = Number(process.env.DEGRAU_PROBE_PORT ?? "9222");
const EXE_PATH =
  process.env.DEGRAU_TEST_EXE ?? "D:\\degrau-teste\\degrau-app.exe";

const UNLOCK_TRACKS = ["factors", "fractions", "decimals", "percent", "powers"];

const PLACEMENT_TARGETS = [
  { label: "placement:powers", track: "powers", expectedCounts: [16, 16, 16] },
  { label: "placement:factors", track: "factors", expectedCounts: [16, 16] },
  {
    label: "placement:fractions",
    track: "fractions",
    expectedCounts: [16, 16, 16, 16],
  },
  {
    label: "placement:percent",
    track: "percent",
    expectedCounts: [20, 20, 20],
  },
  {
    label: "placement:addition",
    track: "addition",
    expectedCounts: [16, 20],
    expectedHorizontal: 16,
    expectedStacked: 20,
  },
  {
    label: "placement:division",
    track: "division",
    expectedCounts: [20],
    expectedHorizontal: 4,
    expectedLongDiv: 16,
  },
  {
    label: "placement:decimals",
    track: "decimals",
    expectedCounts: [16, 20, 16, 12],
    expectedHorizontal: 36,
    expectedStacked: 28,
  },
];

const PRACTICE_TARGETS = [
  {
    label: "practice:multiplication.07",
    track: "multiplication",
    stageId: "multiplication.07",
    expectedCounts: [20],
    expectedStacked: 20,
    minStackedSpaceMm: 28,
  },
  {
    label: "practice:division.03",
    track: "division",
    stageId: "division.03",
    expectedCounts: [20],
    expectedLongDiv: 20,
    expectRemainderBoxes: 20,
  },
];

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

function killProcessTree(pid) {
  if (!pid) return;
  spawnSync("taskkill", ["/PID", String(pid), "/T", "/F"], {
    stdio: "ignore",
    windowsHide: true,
  });
}

async function waitForDegrauPage(browser, timeoutMs = 20_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    for (const ctx of browser.contexts()) {
      for (const page of ctx.pages()) {
        const url = page.url();
        if (url && !url.startsWith("about:")) {
          return page;
        }
      }
    }
    await sleep(250);
  }
  throw new Error("Página principal do Degrau não apareceu no WebView2.");
}

async function inspectPrintDom(page, target) {
  return page.evaluate((cfg) => {
    const TOL = 0.85;
    const MM_TO_PX = 96 / 25.4;
    const MAX_NUM_GAP_PX = 4 * MM_TO_PX + 0.5;
    const issues = [];
    const pages = Array.from(
      document.querySelectorAll('[data-testid="print-page"]'),
    );

    if (pages.length !== cfg.expectedCounts.length) {
      issues.push(
        `${cfg.label}: DOM tem ${pages.length} páginas, esperado ${cfg.expectedCounts.length}`,
      );
    }

    let maxEqDiffPx = 0;
    let maxNumGapPx = 0;
    let maxHeader1Mm = 0;
    let maxHeaderCompactMm = 0;
    let minStackedSpaceMm = Infinity;
    let maxStackedAlignDiffPx = 0;
    let minLongDivWorkMm = Infinity;
    let totalHorizontal = 0;
    let totalStacked = 0;
    let totalLongDiv = 0;
    let totalRemainderBoxes = 0;

    for (let idx = 0; idx < pages.length; idx += 1) {
      const pageEl = pages[idx];
      const pNum = pageEl.getAttribute("data-page-number") ?? String(idx + 1);
      const pageRect = pageEl.getBoundingClientRect();
      const ps = getComputedStyle(pageEl);
      const innerLeft =
        pageRect.left + (Number.parseFloat(ps.paddingLeft) || 0);
      const innerRight =
        pageRect.right - (Number.parseFloat(ps.paddingRight) || 0);
      const innerTop = pageRect.top + (Number.parseFloat(ps.paddingTop) || 0);
      const innerBottom =
        pageRect.bottom - (Number.parseFloat(ps.paddingBottom) || 0);

      const header = pageEl.querySelector(".print-header");
      if (header) {
        const hr = header.getBoundingClientRect();
        const hMm = hr.height / MM_TO_PX;
        if (pNum === "1") {
          maxHeader1Mm = Math.max(maxHeader1Mm, hMm);
          if (hr.height > 30 * MM_TO_PX + 0.75) {
            issues.push(`${cfg.label} p1: header ${hMm.toFixed(1)}mm > 30mm`);
          }
        } else {
          maxHeaderCompactMm = Math.max(maxHeaderCompactMm, hMm);
          if (hr.height > 10 * MM_TO_PX + 0.75) {
            issues.push(
              `${cfg.label} p${pNum}: header compacto ${hMm.toFixed(1)}mm > 10mm`,
            );
          }
        }
        if (
          hr.left < innerLeft - TOL ||
          hr.right > innerRight + TOL ||
          hr.top < innerTop - TOL ||
          hr.bottom > innerBottom + TOL
        ) {
          issues.push(`${cfg.label} p${pNum}: header fora da área útil A4`);
        }
      }

      const rows = Array.from(pageEl.querySelectorAll(".print-question"));
      const stackedCells = Array.from(pageEl.querySelectorAll(".stacked-cell"));
      const longDivCells = Array.from(
        pageEl.querySelectorAll(".long-div-cell"),
      );
      totalHorizontal += rows.length;
      totalStacked += stackedCells.length;
      totalLongDiv += longDivCells.length;

      const pageTotal = rows.length + stackedCells.length + longDivCells.length;
      if (
        idx < cfg.expectedCounts.length &&
        pageTotal !== cfg.expectedCounts[idx]
      ) {
        issues.push(
          `${cfg.label} p${pNum}: ${pageTotal} questões, esperado ${cfg.expectedCounts[idx]}`,
        );
      }

      // Contas horizontais
      for (const row of rows) {
        const testId = row.getAttribute("data-testid") ?? "?";
        const numEl = row.querySelector(".print-question-num");
        const promptEl = row.querySelector(".print-question-prompt");
        if (numEl && promptEl) {
          const gapPx =
            promptEl.getBoundingClientRect().left -
            numEl.getBoundingClientRect().right;
          maxNumGapPx = Math.max(maxNumGapPx, gapPx);
          if (gapPx < -0.5 || gapPx > MAX_NUM_GAP_PX) {
            issues.push(
              `${cfg.label} p${pNum} ${testId}: gap num->conta ${gapPx.toFixed(1)}px > 4mm`,
            );
          }
        }

        for (const cell of Array.from(row.children)) {
          if (cell.scrollWidth > cell.clientWidth + 1) {
            issues.push(
              `${cfg.label} p${pNum} ${testId} (${cell.className}): scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
            );
          }
          const cr = cell.getBoundingClientRect();
          if (
            cr.left < innerLeft - TOL ||
            cr.right > innerRight + TOL ||
            cr.top < innerTop - TOL ||
            cr.bottom > innerBottom + TOL
          ) {
            issues.push(
              `${cfg.label} p${pNum} ${testId} (${cell.className}): célula fora da área útil A4`,
            );
          }
        }

        const descendants = Array.from(
          row.querySelectorAll(
            ".fraction-stacked, .math-blank-box, .math-exp, .print-answer-line, .print-answer-remainder",
          ),
        );
        for (const el of descendants) {
          const er = el.getBoundingClientRect();
          if (
            er.left < innerLeft - TOL ||
            er.right > innerRight + TOL ||
            er.top < innerTop - TOL ||
            er.bottom > innerBottom + TOL
          ) {
            issues.push(
              `${cfg.label} p${pNum} ${testId} (${el.className}): descendente fora da área útil A4`,
            );
          }
        }
      }

      const horizontalCols = Array.from(
        pageEl.querySelectorAll('[data-grid-style="horizontal"]'),
      );
      for (const col of horizontalCols) {
        const eqRows = Array.from(
          col.querySelectorAll(".print-question-row-equation"),
        );
        let baseEqX = null;
        let baseLineLeft = null;
        let baseLineWidth = null;
        for (const row of eqRows) {
          const eqEl = row.querySelector(".print-question-eq");
          const lineEl = row.querySelector(".print-answer-line");
          if (!eqEl || !lineEl) continue;
          const eqX = eqEl.getBoundingClientRect().left;
          const lr = lineEl.getBoundingClientRect();
          if (baseEqX === null) {
            baseEqX = eqX;
            baseLineLeft = lr.left;
            baseLineWidth = lr.width;
          } else {
            maxEqDiffPx = Math.max(maxEqDiffPx, Math.abs(eqX - baseEqX));
            if (Math.abs(eqX - baseEqX) > 0.5) {
              issues.push(
                `${cfg.label} p${pNum}: '=' divergiu ${Math.abs(eqX - baseEqX).toFixed(2)}px`,
              );
            }
            if (
              Math.abs(lr.left - baseLineLeft) > 0.5 ||
              Math.abs(lr.width - baseLineWidth) > 0.5
            ) {
              issues.push(
                `${cfg.label} p${pNum}: linha divergiu (x=${lr.left.toFixed(1)}, w=${lr.width.toFixed(1)})`,
              );
            }
          }
        }
      }

      // Contas armadas (stacked)
      for (const cell of stackedCells) {
        const cid = cell.getAttribute("data-testid") ?? "?";
        if (cell.scrollWidth > cell.clientWidth + 1) {
          issues.push(
            `${cfg.label} p${pNum} ${cid}: scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
          );
        }
        const cr = cell.getBoundingClientRect();
        if (
          cr.left < innerLeft - TOL ||
          cr.right > innerRight + TOL ||
          cr.top < innerTop - TOL ||
          cr.bottom > innerBottom + TOL
        ) {
          issues.push(
            `${cfg.label} p${pNum} ${cid}: célula armada fora da área útil A4`,
          );
        }

        const spaceEl = cell.querySelector(".stacked-answer-space");
        if (spaceEl) {
          const spaceMm = spaceEl.getBoundingClientRect().height / MM_TO_PX;
          minStackedSpaceMm = Math.min(minStackedSpaceMm, spaceMm);
          const minReq = cell.classList.contains("stacked-cell-2x2")
            ? (cfg.minStackedSpaceMm ?? 28)
            : 9;
          if (spaceMm < minReq - 0.5) {
            issues.push(
              `${cfg.label} p${pNum} ${cid}: espaço armada ${spaceMm.toFixed(1)}mm < ${minReq}mm`,
            );
          }
        }

        const isDecimal = cell.querySelector(".stacked-calc-decimal") !== null;
        if (isDecimal) {
          const commas = Array.from(cell.querySelectorAll(".stacked-comma"));
          if (commas.length >= 2) {
            const x0 = commas[0].getBoundingClientRect().left;
            for (const c of commas.slice(1)) {
              const diff = Math.abs(c.getBoundingClientRect().left - x0);
              maxStackedAlignDiffPx = Math.max(maxStackedAlignDiffPx, diff);
              if (diff > 0.5) {
                issues.push(
                  `${cfg.label} p${pNum} ${cid}: vírgula desalinhada ${diff.toFixed(2)}px`,
                );
              }
            }
          }
        } else {
          const operands = Array.from(
            cell.querySelectorAll(".stacked-operand"),
          );
          if (operands.length >= 2) {
            const r0 = operands[0].getBoundingClientRect().right;
            for (const op of operands.slice(1)) {
              const diff = Math.abs(op.getBoundingClientRect().right - r0);
              maxStackedAlignDiffPx = Math.max(maxStackedAlignDiffPx, diff);
              if (diff > 0.5) {
                issues.push(
                  `${cfg.label} p${pNum} ${cid}: algarismos desalinhados ${diff.toFixed(2)}px`,
                );
              }
            }
          }
        }
      }

      // Divisão na chave (long_division)
      for (const cell of longDivCells) {
        const cid = cell.getAttribute("data-testid") ?? "?";
        if (cell.scrollWidth > cell.clientWidth + 1) {
          issues.push(
            `${cfg.label} p${pNum} ${cid}: scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
          );
        }
        const cr = cell.getBoundingClientRect();
        if (
          cr.left < innerLeft - TOL ||
          cr.right > innerRight + TOL ||
          cr.top < innerTop - TOL ||
          cr.bottom > innerBottom + TOL
        ) {
          issues.push(
            `${cfg.label} p${pNum} ${cid}: célula divisão fora da área útil A4`,
          );
        }
        const workEl = cell.querySelector(".long-div-work-space");
        if (workEl) {
          const workMm = workEl.getBoundingClientRect().height / MM_TO_PX;
          minLongDivWorkMm = Math.min(minLongDivWorkMm, workMm);
          if (workMm < 22 - 0.5) {
            issues.push(
              `${cfg.label} p${pNum} ${cid}: espaço divisão ${workMm.toFixed(1)}mm < 22mm`,
            );
          }
        }
        const qEl = cell.querySelector(".long-div-quotient-space");
        if (qEl) {
          const qr = qEl.getBoundingClientRect();
          if (qr.width / MM_TO_PX < 13.5 || qr.height / MM_TO_PX < 7.5) {
            issues.push(
              `${cfg.label} p${pNum} ${cid}: área quociente pequena (${(qr.width / MM_TO_PX).toFixed(1)}×${(qr.height / MM_TO_PX).toFixed(1)}mm)`,
            );
          }
        }
        const remBox = cell.querySelector(
          '[data-testid="long-div-remainder-box"]',
        );
        if (remBox) {
          totalRemainderBoxes += 1;
          const rr = remBox.getBoundingClientRect();
          if (rr.width / MM_TO_PX < 9.5 || rr.height / MM_TO_PX < 6.5) {
            issues.push(
              `${cfg.label} p${pNum} ${cid}: caixa resto pequena (${(rr.width / MM_TO_PX).toFixed(1)}×${(rr.height / MM_TO_PX).toFixed(1)}mm)`,
            );
          }
        }
      }
    }

    if (
      cfg.expectedHorizontal !== undefined &&
      totalHorizontal !== cfg.expectedHorizontal
    ) {
      issues.push(
        `${cfg.label}: horizontais ${totalHorizontal} != ${cfg.expectedHorizontal}`,
      );
    }
    if (
      cfg.expectedStacked !== undefined &&
      totalStacked !== cfg.expectedStacked
    ) {
      issues.push(
        `${cfg.label}: armadas ${totalStacked} != ${cfg.expectedStacked}`,
      );
    }
    if (
      cfg.expectedLongDiv !== undefined &&
      totalLongDiv !== cfg.expectedLongDiv
    ) {
      issues.push(
        `${cfg.label}: divisão chave ${totalLongDiv} != ${cfg.expectedLongDiv}`,
      );
    }
    if (
      cfg.expectRemainderBoxes !== undefined &&
      totalRemainderBoxes !== cfg.expectRemainderBoxes
    ) {
      issues.push(
        `${cfg.label}: caixas resto ${totalRemainderBoxes} != ${cfg.expectRemainderBoxes}`,
      );
    }

    return {
      domPages: pages.length,
      counts: {
        horizontal: totalHorizontal,
        stacked: totalStacked,
        longDivision: totalLongDiv,
        remainderBoxes: totalRemainderBoxes,
      },
      maxEqDiffPx: Number(maxEqDiffPx.toFixed(2)),
      maxNumGapMm: Number((maxNumGapPx / MM_TO_PX).toFixed(2)),
      maxHeader1Mm: Number(maxHeader1Mm.toFixed(2)),
      maxHeaderCompactMm: Number(maxHeaderCompactMm.toFixed(2)),
      ...(Number.isFinite(minStackedSpaceMm)
        ? {
            minStackedSpaceMm: Number(minStackedSpaceMm.toFixed(2)),
            maxStackedAlignDiffPx: Number(maxStackedAlignDiffPx.toFixed(2)),
          }
        : {}),
      ...(Number.isFinite(minLongDivWorkMm)
        ? { minLongDivWorkMm: Number(minLongDivWorkMm.toFixed(2)) }
        : {}),
      issues,
    };
  }, target);
}

async function probeCurrentPreview(page, cdp, target) {
  await cdp.send("Emulation.setEmulatedMedia", { media: "print" });
  await sleep(250);

  const domMetrics = await inspectPrintDom(page, target);

  const pdfResp = await cdp.send("Page.printToPDF", {
    preferCSSPageSize: true,
    printBackground: false,
    displayHeaderFooter: false,
  });
  const pdfBuf = Buffer.from(pdfResp.data, "base64");
  const pdfPages = countPdfPages(pdfBuf);
  const boxes = extractPdfMediaBoxes(pdfBuf);
  const box0 = boxes[0] ?? { width: 0, height: 0 };

  const widthOk = Math.abs(box0.width - A4_WIDTH_PT) <= 1.0;
  const heightOk = Math.abs(box0.height - A4_HEIGHT_PT) <= 1.0;
  const pagesOk = pdfPages === target.expectedCounts.length;
  const domOk = domMetrics.issues.length === 0;

  await cdp.send("Emulation.setEmulatedMedia", { media: "screen" });

  return {
    label: target.label,
    passed: widthOk && heightOk && pagesOk && domOk,
    expectedPages: target.expectedCounts.length,
    pdfPages,
    mediaBoxPt: box0,
    dom: domMetrics,
  };
}

async function main() {
  if (process.platform !== "win32") {
    console.error("print-probe.mjs é exclusivo para Windows (WebView2).");
    process.exit(1);
  }
  if (!fs.existsSync(EXE_PATH)) {
    console.error(`Executável de teste não encontrado em: ${EXE_PATH}`);
    process.exit(1);
  }

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "degrau-print-probe-"));
  const dataDir = path.join(tmpDir, "data");
  const webviewDir = path.join(tmpDir, "webview2");
  fs.mkdirSync(dataDir, { recursive: true });
  fs.mkdirSync(webviewDir, { recursive: true });

  console.log(`Iniciando sonda WebView2 com: ${EXE_PATH}`);
  console.log(`DEGRAU_DATA_DIR isolado: ${dataDir}`);

  const child = spawn(EXE_PATH, [], {
    env: {
      ...process.env,
      DEGRAU_DATA_DIR: dataDir,
      WEBVIEW2_USER_DATA_FOLDER: webviewDir,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${DEBUG_PORT}`,
    },
    stdio: "ignore",
    windowsHide: false,
  });

  let browser = null;
  let allPassed = true;
  const results = [];

  try {
    const versionInfo = await waitForCdp(DEBUG_PORT);
    console.log(`WebView2 CDP conectado: ${versionInfo.Browser}`);

    browser = await chromium.connectOverCDP(`http://127.0.0.1:${DEBUG_PORT}`);
    const page = await waitForDegrauPage(browser);
    page.setDefaultTimeout(15_000);

    // 1. Criar aluno "Lucas" no banco SQLite isolado
    await page
      .getByTestId("welcome-create-student-btn")
      .waitFor({ state: "visible" });
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Lucas");
    await page.getByTestId("confirm-create-student-btn").click();
    await page
      .getByTestId("student-selector-bar")
      .waitFor({ state: "visible" });

    // 2. Liberar trilhas bloqueadas no Painel dos Pais
    await page.getByTestId("nav-panel-btn").click();
    await page.getByTestId("pin-setup-form").waitFor({ state: "visible" });
    await page.getByTestId("setup-pin-input").fill("1357");
    await page.getByTestId("setup-pin-confirm-input").fill("1357");
    await page.getByTestId("setup-pin-submit-btn").click();
    await page.getByTestId("recovery-saved-checkbox").check();
    await page.getByTestId("recovery-continue-btn").click();
    await page.getByTestId("panel-dashboard").waitFor({ state: "visible" });

    const studentSelect = page.getByTestId("panel-student-select");
    const lucasVal = await studentSelect
      .locator("option", { hasText: "Lucas" })
      .getAttribute("value");
    if (!lucasVal) {
      throw new Error("Aluno Lucas não encontrado no seletor do Painel.");
    }
    await studentSelect.selectOption(lucasVal);

    for (const track of UNLOCK_TRACKS) {
      await page.getByTestId(`panel-track-toggle-${track}`).click();
      await page
        .getByTestId(`panel-track-status-${track}`)
        .waitFor({ state: "visible" });
    }

    await page.getByTestId("panel-back-home-btn").click();
    await page
      .getByTestId("student-selector-bar")
      .waitFor({ state: "visible" });

    const cdp = await page.context().newCDPSession(page);

    // 3. Folhas de nivelamento (em linha + mistas)
    for (const target of PLACEMENT_TARGETS) {
      await page.getByTestId(`placement-paper-${target.track}`).click();
      await page
        .getByTestId("printable-worksheet-doc")
        .waitFor({ state: "visible" });

      const result = await probeCurrentPreview(page, cdp, target);
      if (!result.passed) allPassed = false;
      results.push(result);

      await page.getByTestId("close-preview-btn").click();
      await page.getByTestId("worksheets-table").waitFor({ state: "visible" });
      await page.getByTestId("worksheets-back-home-btn").click();
      await page
        .getByTestId("student-selector-bar")
        .waitFor({ state: "visible" });
    }

    // 4. Folhas de treino (armada 2×2 e divisão na chave com resto)
    await page.getByTestId("home-generate-worksheets-btn").click();
    await page
      .getByTestId("generate-worksheets-form")
      .waitFor({ state: "visible" });

    for (const target of PRACTICE_TARGETS) {
      await page
        .getByTestId("generate-track-select")
        .selectOption(target.track);
      await page
        .getByTestId("generate-stage-select")
        .selectOption(target.stageId);
      await page.getByTestId("generate-count-select").selectOption("1");
      await page.getByTestId("generate-and-print-btn").click();
      await page
        .getByTestId("printable-worksheet-doc")
        .waitFor({ state: "visible" });

      const result = await probeCurrentPreview(page, cdp, target);
      if (!result.passed) allPassed = false;
      results.push(result);

      await page.getByTestId("close-preview-btn").click();
      await page.getByTestId("tab-worksheets-generate").click();
      await page
        .getByTestId("generate-worksheets-form")
        .waitFor({ state: "visible" });
    }

    const summary = {
      webview2Browser: versionInfo.Browser,
      exePath: EXE_PATH,
      allPassed,
      totalCases: results.length,
      passedCases: results.filter((r) => r.passed).length,
      results,
    };
    console.log("\n=== RESULTADO PRINT-PROBE A4 (WEBVIEW2 REAL) ===");
    console.log(JSON.stringify(summary, null, 2));

    if (!allPassed) {
      process.exitCode = 1;
    }
  } finally {
    if (browser) {
      try {
        await browser.close();
      } catch {
        // ignora erro ao fechar conexão CDP
      }
    }
    killProcessTree(child.pid);
    await sleep(600);
    try {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    } catch {
      // ignora lock residual do WebView2
    }
  }
}

main().catch((err) => {
  console.error("FALHA em print-probe.mjs:", err);
  process.exit(1);
});
