#!/usr/bin/env node
/**
 * Sonda de impressão no motor real (WebView2 / Windows, canal de teste apenas).
 *
 * Inicia D:\degrau-teste\degrau-app.exe com DEGRAU_DATA_DIR temporário e
 * WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"
 * (somente por variável de ambiente — nunca em tauri.conf.json nem em prod),
 * conecta via chromium.connectOverCDP, abre as folhas de nivelamento de
 * powers (6p), factors (4p) e fractions (8p), valida contenção/alinhamento
 * e gera PDFs via CDP Page.printToPDF({ preferCSSPageSize: true }).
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

const TARGETS = [
  { track: "powers", expectedPages: 3, expectedPerPage: 16 },
  { track: "factors", expectedPages: 2, expectedPerPage: 16 },
  { track: "fractions", expectedPages: 4, expectedPerPage: 16 },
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

async function inspectPrintDom(page, track, expectedPages, expectedPerPage) {
  return page.evaluate(
    ({ currentTrack, expPages, expPerPage }) => {
      const TOL = 0.75;
      const MM_TO_PX = 96 / 25.4;
      const MAX_NUM_GAP_PX = 4 * MM_TO_PX + 0.5;
      const issues = [];
      const pages = Array.from(
        document.querySelectorAll('[data-testid="print-page"]'),
      );

      if (pages.length !== expPages) {
        issues.push(
          `${currentTrack}: DOM tem ${pages.length} páginas, esperado ${expPages}`,
        );
      }

      let maxEqDiffPx = 0;
      let maxNumGapPx = 0;
      let maxHeader1Mm = 0;
      let maxHeaderCompactMm = 0;

      for (const pageEl of pages) {
        const pNum = pageEl.getAttribute("data-page-number") ?? "?";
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
              issues.push(
                `${currentTrack} p1: header ${hMm.toFixed(1)}mm > 30mm`,
              );
            }
          } else {
            maxHeaderCompactMm = Math.max(maxHeaderCompactMm, hMm);
            if (hr.height > 10 * MM_TO_PX + 0.75) {
              issues.push(
                `${currentTrack} p${pNum}: header compacto ${hMm.toFixed(1)}mm > 10mm`,
              );
            }
          }
          if (
            hr.left < innerLeft - TOL ||
            hr.right > innerRight + TOL ||
            hr.top < innerTop - TOL ||
            hr.bottom > innerBottom + TOL
          ) {
            issues.push(
              `${currentTrack} p${pNum}: header fora da área útil A5`,
            );
          }
        }

        const rows = Array.from(pageEl.querySelectorAll(".print-question"));
        if (rows.length !== expPerPage) {
          issues.push(
            `${currentTrack} p${pNum}: ${rows.length} questões, esperado ${expPerPage}`,
          );
        }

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
                `${currentTrack} p${pNum} ${testId}: gap num->conta ${gapPx.toFixed(1)}px > 4mm`,
              );
            }
          }

          for (const cell of Array.from(row.children)) {
            if (cell.scrollWidth > cell.clientWidth + 1) {
              issues.push(
                `${currentTrack} p${pNum} ${testId} (${cell.className}): scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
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
                `${currentTrack} p${pNum} ${testId} (${cell.className}): célula fora da área útil A5`,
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
                `${currentTrack} p${pNum} ${testId} (${el.className}): descendente fora da área útil A5`,
              );
            }
          }
        }

        const cols = Array.from(
          pageEl.querySelectorAll('[data-testid="print-questions-grid"]'),
        );
        for (const col of cols) {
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
                  `${currentTrack} p${pNum}: '=' divergiu ${Math.abs(eqX - baseEqX).toFixed(2)}px`,
                );
              }
              if (
                Math.abs(lr.left - baseLineLeft) > 0.5 ||
                Math.abs(lr.width - baseLineWidth) > 0.5
              ) {
                issues.push(
                  `${currentTrack} p${pNum}: linha divergiu (x=${lr.left.toFixed(1)}, w=${lr.width.toFixed(1)})`,
                );
              }
            }
          }
        }
      }

      return {
        domPages: pages.length,
        maxEqDiffPx: Number(maxEqDiffPx.toFixed(2)),
        maxNumGapMm: Number((maxNumGapPx / MM_TO_PX).toFixed(2)),
        maxHeader1Mm: Number(maxHeader1Mm.toFixed(2)),
        maxHeaderCompactMm: Number(maxHeaderCompactMm.toFixed(2)),
        issues,
      };
    },
    {
      currentTrack: track,
      expPages: expectedPages,
      expPerPage: expectedPerPage,
    },
  );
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

    // 2. Liberar factors, fractions e powers no Painel dos Pais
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

    for (const t of TARGETS) {
      await page.getByTestId(`panel-track-toggle-${t.track}`).click();
      await page
        .getByTestId(`panel-track-status-${t.track}`)
        .waitFor({ state: "visible" });
    }

    await page.getByTestId("panel-back-home-btn").click();
    await page
      .getByTestId("student-selector-bar")
      .waitFor({ state: "visible" });

    const cdp = await page.context().newCDPSession(page);

    // 3. Abrir cada folha de nivelamento e validar via CDP Page.printToPDF
    for (const target of TARGETS) {
      await page.getByTestId(`placement-paper-${target.track}`).click();
      await page
        .getByTestId("printable-worksheet-doc")
        .waitFor({ state: "visible" });

      // Simular mídia print no motor real do WebView2
      await cdp.send("Emulation.setEmulatedMedia", { media: "print" });
      await sleep(250);

      const domMetrics = await inspectPrintDom(
        page,
        target.track,
        target.expectedPages,
        target.expectedPerPage,
      );

      // Conferir efeito da neutralização de título e URL antes do printToPDF
      const chromeBefore = await page.evaluate(() => ({
        title: document.title,
        url: window.location.href,
      }));

      // Gerar PDF A5 real com preferCSSPageSize: true (sem cabeçalho do navegador)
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
      const pagesOk = pdfPages === target.expectedPages;
      const domOk = domMetrics.issues.length === 0;

      // Medição complementar em powers: impacto da neutralização de document.title + URL
      let headerNeutralization = null;
      if (target.track === "powers") {
        const savedTitle = await page.evaluate(() => document.title);
        const savedPath = await page.evaluate(
          () =>
            `${window.location.pathname}${window.location.search}${window.location.hash}`,
        );
        const pdfWithChromeBefore = await cdp.send("Page.printToPDF", {
          preferCSSPageSize: true,
          printBackground: false,
          displayHeaderFooter: true,
        });
        await page.evaluate(() => {
          document.title = "\u00A0";
          window.history.replaceState(window.history.state, "", "/");
        });
        const chromeAfter = await page.evaluate(() => ({
          title: document.title,
          url: window.location.href,
        }));
        const pdfWithChromeAfter = await cdp.send("Page.printToPDF", {
          preferCSSPageSize: true,
          printBackground: false,
          displayHeaderFooter: true,
        });
        await page.evaluate(
          ({ t, p }) => {
            document.title = t;
            window.history.replaceState(window.history.state, "", p);
          },
          { t: savedTitle, p: savedPath },
        );
        headerNeutralization = {
          before: chromeBefore,
          after: chromeAfter,
          pdfBytesWithHeaderBefore: Buffer.from(
            pdfWithChromeBefore.data,
            "base64",
          ).length,
          pdfBytesWithHeaderAfter: Buffer.from(
            pdfWithChromeAfter.data,
            "base64",
          ).length,
        };
      }

      await cdp.send("Emulation.setEmulatedMedia", { media: "screen" });

      const passed = widthOk && heightOk && pagesOk && domOk;
      if (!passed) {
        allPassed = false;
      }

      results.push({
        track: target.track,
        passed,
        expectedPages: target.expectedPages,
        pdfPages,
        mediaBoxPt: box0,
        dom: domMetrics,
        ...(headerNeutralization ? { headerNeutralization } : {}),
      });

      // Voltar para Home antes da próxima trilha
      await page.getByTestId("close-preview-btn").click();
      await page.getByTestId("worksheets-table").waitFor({ state: "visible" });
      await page.locator('a[href="/"]').first().click();
      await page
        .getByTestId("student-selector-bar")
        .waitFor({ state: "visible" });
    }

    const summary = {
      webview2Browser: versionInfo.Browser,
      exePath: EXE_PATH,
      allPassed,
      results,
    };
    console.log("\n=== RESULTADO PRINT-PROBE (WEBVIEW2 REAL) ===");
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
