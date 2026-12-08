import fs from "node:fs";
import path from "node:path";
import { expect, test, type Page } from "@playwright/test";

interface GoldenQuestion {
  stage_id: string;
  prompt: string;
  answer: { kind: string };
  layout?: "equation" | "blank";
}

interface GoldenFile {
  stages: Record<string, GoldenQuestion[]>;
}

const GOLDEN_DIR = path.resolve(process.cwd(), "crates/core/tests/golden");
const GOLDEN_FILES = [
  "engine_v1_blocks.json",
  "engine_v2_factors.json",
  "engine_v3_fractions.json",
  "engine_v4_decimals.json",
  "engine_v5_percent.json",
  "engine_v6_powers.json",
];

const ALL_TRACKS = [
  "addition",
  "subtraction",
  "multiplication",
  "division",
  "factors",
  "fractions",
  "decimals",
  "percent",
  "powers",
] as const;

type Track = (typeof ALL_TRACKS)[number];

const A4_WIDTH_PT = 595.28;
const A4_HEIGHT_PT = 841.89;

function loadAllGoldenStages(): Record<string, GoldenQuestion[]> {
  const all: Record<string, GoldenQuestion[]> = {};
  for (const file of GOLDEN_FILES) {
    const raw = fs.readFileSync(path.join(GOLDEN_DIR, file), "utf-8");
    const parsed = JSON.parse(raw) as GoldenFile;
    for (const [stageId, questions] of Object.entries(parsed.stages)) {
      all[stageId] = questions;
    }
  }
  return all;
}

function countPdfPages(buffer: Buffer): number {
  const raw = buffer.toString("latin1");
  const matches = raw.match(/\/Type\s*\/Page\b(?!s)/g);
  return matches ? matches.length : 0;
}

function extractPdfMediaBoxes(
  buffer: Buffer,
): Array<{ width: number; height: number }> {
  const raw = buffer.toString("latin1");
  const regex =
    /\/MediaBox\s*\[\s*([\d.]+)\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)\s*\]/g;
  const boxes: Array<{ width: number; height: number }> = [];
  let m: RegExpExecArray | null;
  while ((m = regex.exec(raw)) !== null) {
    const x1 = Number.parseFloat(m[1]);
    const y1 = Number.parseFloat(m[2]);
    const x2 = Number.parseFloat(m[3]);
    const y2 = Number.parseFloat(m[4]);
    boxes.push({ width: x2 - x1, height: y2 - y1 });
  }
  return boxes;
}

async function spaNavigate(page: Page, href: string) {
  await page.evaluate((targetHref) => {
    const a = document.createElement("a");
    a.href = targetHref;
    a.style.display = "none";
    document.body.appendChild(a);
    a.click();
    a.remove();
  }, href);
}

async function setupStudentForPrint(page: Page): Promise<string> {
  await page.goto("/");
  await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
    timeout: 15_000,
  });
  await page.getByTestId("welcome-create-student-btn").click();
  await page.getByLabel("Nome do aluno").fill("Lucas");
  await page.getByTestId("confirm-create-student-btn").click();
  await expect(page.getByTestId("student-selector-bar")).toBeVisible();

  const studentId = await page.getByTestId("student-select").inputValue();
  expect(studentId).toBeTruthy();
  return studentId;
}

async function registerGoldenWorksheet(
  page: Page,
  input: {
    studentId: string;
    track: Track;
    stageId: string | null;
    kind: "practice" | "placement";
    targetMinutes?: number | null;
    questions: GoldenQuestion[];
  },
): Promise<string> {
  return page.evaluate((payload) => {
    const api = (
      window as unknown as {
        __DEGRAU_MOCK_BACKEND__?: {
          registerWorksheet: (arg: unknown) => { worksheet_id: string };
        };
      }
    ).__DEGRAU_MOCK_BACKEND__;
    if (!api) throw new Error("__DEGRAU_MOCK_BACKEND__ indisponível");
    const created = api.registerWorksheet({
      studentId: payload.studentId,
      track: payload.track,
      stageId: payload.stageId,
      kind: payload.kind,
      targetMinutes: payload.targetMinutes ?? null,
      questions: payload.questions.map((q, idx) => ({
        position: idx + 1,
        stageId: q.stage_id,
        prompt: q.prompt,
        answerKind: q.answer.kind,
        layout: q.layout ?? "equation",
      })),
    });
    return created.worksheet_id;
  }, input);
}

test.describe("Fase 14 — Impressão A4 Retrato, Alinhamento, Estouro, Tipografia, Lacunas e PDF", () => {
  test("(1), (3), (4), (5), (6), (7) valida alinhamento e distância número->conta <= 4mm, tipografia, @page margin 0 (A4 retrato), PDFs A4, lacunas, dica de impressão, botão Home e zero requisições externas", async ({
    page,
  }) => {
    const externalRequests: string[] = [];
    const pageErrors: string[] = [];
    page.on("pageerror", (err) => pageErrors.push(err.message));
    page.on("request", (req) => {
      const url = req.url();
      if (
        !url.startsWith("http://localhost:4173") &&
        !url.startsWith("http://127.0.0.1:4173") &&
        !url.startsWith("data:")
      ) {
        externalRequests.push(url);
      }
    });

    const goldenStages = loadAllGoldenStages();
    expect(Object.keys(goldenStages)).toHaveLength(97);

    const studentId = await setupStudentForPrint(page);

    // Botão "Descobrir ponto de partida" na Home em uma única linha
    const inviteBtn = page.getByTestId("placement-invite-btn");
    await expect(inviteBtn).toBeVisible();
    const inviteMetrics = await inviteBtn.evaluate((el) => {
      const span = el.querySelector("span");
      const spanRect = span?.getBoundingClientRect();
      const lineHeight = span
        ? Number.parseFloat(getComputedStyle(span).lineHeight) || 20
        : 20;
      return {
        spanHeight: spanRect?.height ?? 0,
        lineHeight,
      };
    });
    expect(inviteMetrics.spanHeight).toBeLessThanOrEqual(
      inviteMetrics.lineHeight * 1.45,
    );

    // (5) Verifica @page efetivo com margin 0 e @page sheet em A4 portrait
    const pageRules = await page.evaluate(() => {
      const found: Array<{ selector: string; margin: string; size: string }> =
        [];
      const walk = (rules: CSSRuleList) => {
        for (const rule of Array.from(rules)) {
          if (rule.type === CSSRule.PAGE_RULE) {
            const pr = rule as CSSPageRule;
            found.push({
              selector: pr.selectorText,
              margin: pr.style.margin || pr.style.marginTop,
              size: pr.style.getPropertyValue("size"),
            });
          } else if ("cssRules" in rule) {
            walk((rule as CSSGroupingRule).cssRules);
          }
        }
      };
      for (const sheet of Array.from(document.styleSheets)) {
        try {
          walk(sheet.cssRules);
        } catch {
          // ignore cross-origin
        }
      }
      return found;
    });
    expect(pageRules.length).toBeGreaterThanOrEqual(3);
    for (const rule of pageRules) {
      expect(
        rule.margin === "0px" || rule.margin === "0",
        `@page ${rule.selector} deve ter margin 0 (atual: ${rule.margin})`,
      ).toBe(true);
    }
    const sheetRule = pageRules.find((r) => r.selector.includes("sheet"));
    expect(sheetRule).toBeDefined();
    expect(sheetRule?.size.toLowerCase()).toContain("a4");
    expect(sheetRule?.size.toLowerCase()).not.toContain("landscape");

    // (1) Alinhamento por getBoundingClientRect em cada página A4 horizontal + distância número->conta <= 4mm
    const alignmentStages: Array<{ stageId: string; track: Track }> = [
      { stageId: "addition.01", track: "addition" },
      { stageId: "addition.04", track: "addition" },
      { stageId: "subtraction.04", track: "subtraction" },
      { stageId: "multiplication.05", track: "multiplication" },
      { stageId: "fractions.16", track: "fractions" },
      { stageId: "decimals.10", track: "decimals" },
      { stageId: "percent.12", track: "percent" },
      { stageId: "factors.06", track: "factors" },
      { stageId: "powers.05", track: "powers" },
      { stageId: "powers.12", track: "powers" },
    ];

    const alignIds: string[] = [];
    for (const { stageId, track } of alignmentStages) {
      const id = await registerGoldenWorksheet(page, {
        studentId,
        track,
        stageId,
        kind: "practice",
        targetMinutes: 7,
        questions: goldenStages[stageId],
      });
      alignIds.push(id);
    }

    await spaNavigate(page, `/worksheets?printIds=${alignIds.join(",")}`);
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();

    // Confere dica calma recolhível "Como imprimir limpo em A4"
    await expect(page.getByTestId("print-guide-panel")).toHaveCount(0);
    await page.getByTestId("print-guide-toggle").click();
    await expect(page.getByTestId("print-guide-panel")).toContainText(
      "Cabeçalhos e rodapés",
    );
    await page.getByTestId("print-guide-toggle").click();
    await expect(page.getByTestId("print-guide-panel")).toHaveCount(0);

    await page.emulateMedia({ media: "print" });

    const alignmentReport = await page.evaluate(() => {
      const MM_TO_PX = 96 / 25.4;
      const MAX_NUM_GAP_PX = 4 * MM_TO_PX + 0.5;
      const pages = Array.from(
        document.querySelectorAll<HTMLElement>('[data-testid="print-page"]'),
      );
      const issues: string[] = [];
      for (let pIdx = 0; pIdx < pages.length; pIdx += 1) {
        const pageEl = pages[pIdx];
        const code = pageEl.dataset.worksheetCode ?? String(pIdx);
        const pNum = pageEl.dataset.pageNumber ?? "?";
        const cols = Array.from(
          pageEl.querySelectorAll<HTMLElement>(
            '[data-testid="print-questions-grid"]',
          ),
        );
        if (cols.length !== 2) {
          issues.push(
            `${code} p${pNum}: esperado 2 colunas, achou ${cols.length}`,
          );
          continue;
        }
        for (let cIdx = 0; cIdx < cols.length; cIdx += 1) {
          const rows = Array.from(
            cols[cIdx].querySelectorAll<HTMLElement>(
              ".print-question-row-equation",
            ),
          );
          if (rows.length !== 10) {
            issues.push(
              `${code} p${pNum} col${cIdx}: esperado 10 linhas, achou ${rows.length}`,
            );
            continue;
          }
          const eqs = rows.map((r) =>
            r.querySelector<HTMLElement>(".print-question-eq")!,
          );
          const lines = rows.map((r) =>
            r.querySelector<HTMLElement>(".print-answer-line")!,
          );
          const baseEqX = eqs[0].getBoundingClientRect().left;
          const baseLineRect = lines[0].getBoundingClientRect();

          for (let i = 0; i < rows.length; i += 1) {
            const numRect = rows[i]
              .querySelector<HTMLElement>(".print-question-num")!
              .getBoundingClientRect();
            const promptRect = rows[i]
              .querySelector<HTMLElement>(".print-question-prompt")!
              .getBoundingClientRect();
            const gapPx = promptRect.left - numRect.right;
            if (gapPx < 0 || gapPx > MAX_NUM_GAP_PX) {
              issues.push(
                `${code} p${pNum} col${cIdx} linha ${i + 1}: distância número->conta ${gapPx.toFixed(1)}px fora de [0, 4mm]`,
              );
            }
            const eqX = eqs[i].getBoundingClientRect().left;
            if (Math.abs(eqX - baseEqX) > 0.5) {
              issues.push(
                `${code} p${pNum} col${cIdx} linha ${i + 1}: x '=' divergiu (${eqX.toFixed(2)} vs ${baseEqX.toFixed(2)})`,
              );
            }
            const lr = lines[i].getBoundingClientRect();
            if (Math.abs(lr.left - baseLineRect.left) > 0.5) {
              issues.push(
                `${code} p${pNum} col${cIdx} linha ${i + 1}: x linha divergiu (${lr.left.toFixed(2)} vs ${baseLineRect.left.toFixed(2)})`,
              );
            }
            if (Math.abs(lr.width - baseLineRect.width) > 0.5) {
              issues.push(
                `${code} p${pNum} col${cIdx} linha ${i + 1}: largura linha divergiu (${lr.width.toFixed(2)} vs ${baseLineRect.width.toFixed(2)})`,
              );
            }
          }
          if (baseLineRect.width < 105) {
            issues.push(
              `${code} p${pNum} col${cIdx}: largura linha ${baseLineRect.width.toFixed(1)}px < 28mm`,
            );
          }
        }
      }
      return issues;
    });
    expect(alignmentReport).toEqual([]);

    // (4) PDFs de treino (20 questões => EXATAMENTE 1 página A4 retrato) com e sem Exemplo
    await page.emulateMedia({ media: "screen" });
    await spaNavigate(page, "/");
    await expect(page.getByTestId("student-selector-bar")).toBeVisible();

    const examplePdfStages: Array<{
      stageId: string;
      track: Track;
      hasExample: boolean;
    }> = [
      { stageId: "addition.05", track: "addition", hasExample: false },
      { stageId: "fractions.05", track: "fractions", hasExample: true },
      { stageId: "decimals.01", track: "decimals", hasExample: true },
      { stageId: "percent.02", track: "percent", hasExample: true },
      { stageId: "powers.05", track: "powers", hasExample: true },
      { stageId: "powers.12", track: "powers", hasExample: true },
    ];

    for (const item of examplePdfStages) {
      const wsId = await registerGoldenWorksheet(page, {
        studentId,
        track: item.track,
        stageId: item.stageId,
        kind: "practice",
        targetMinutes: 7,
        questions: goldenStages[item.stageId],
      });
      await spaNavigate(page, `/worksheets?printIds=${wsId}`);
      await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
      if (item.hasExample) {
        await expect(page.getByTestId("print-example-box")).toBeVisible();
      } else {
        await expect(page.getByTestId("print-example-box")).toHaveCount(0);
      }

      await page.emulateMedia({ media: "print" });
      const pdf = await page.pdf({
        preferCSSPageSize: true,
        printBackground: false,
      });
      expect(countPdfPages(pdf), `PDF treino ${item.stageId}`).toBe(1);
      const boxes = extractPdfMediaBoxes(pdf);
      expect(boxes.length).toBeGreaterThanOrEqual(1);
      expect(
        Math.abs(boxes[0].width - A4_WIDTH_PT),
        `MediaBox A4 width ${item.stageId}`,
      ).toBeLessThanOrEqual(1);
      expect(
        Math.abs(boxes[0].height - A4_HEIGHT_PT),
        `MediaBox A4 height ${item.stageId}`,
      ).toBeLessThanOrEqual(1);

      await page.emulateMedia({ media: "screen" });
      await spaNavigate(page, "/");
      await expect(page.getByTestId("student-selector-bar")).toBeVisible();
    }

    // (3) e (4) Nivelamentos de TODAS as 9 trilhas com número de páginas A4 esperado e tipografia idêntica entre páginas
    const placementCases: Array<{
      track: Track;
      stageCount: number;
      expectedPages: number;
      expectedCountsPerPage: number[];
    }> = [
      {
        track: "addition",
        stageCount: 9,
        expectedPages: 2,
        expectedCountsPerPage: [16, 20],
      },
      {
        track: "subtraction",
        stageCount: 9,
        expectedPages: 2,
        expectedCountsPerPage: [16, 20],
      },
      {
        track: "multiplication",
        stageCount: 7,
        expectedPages: 2,
        expectedCountsPerPage: [20, 8],
      },
      {
        track: "division",
        stageCount: 5,
        expectedPages: 1,
        expectedCountsPerPage: [20],
      },
      {
        track: "factors",
        stageCount: 8,
        expectedPages: 2,
        expectedCountsPerPage: [16, 16],
      },
      {
        track: "fractions",
        stageCount: 16,
        expectedPages: 4,
        expectedCountsPerPage: [16, 16, 16, 16],
      },
      {
        track: "decimals",
        stageCount: 16,
        expectedPages: 4,
        expectedCountsPerPage: [16, 20, 16, 12],
      },
      {
        track: "percent",
        stageCount: 15,
        expectedPages: 3,
        expectedCountsPerPage: [20, 20, 20],
      },
      {
        track: "powers",
        stageCount: 12,
        expectedPages: 3,
        expectedCountsPerPage: [16, 16, 16],
      },
    ];

    for (const pc of placementCases) {
      const qs: GoldenQuestion[] = [];
      for (let s = 1; s <= pc.stageCount; s += 1) {
        const sid = `${pc.track}.${String(s).padStart(2, "0")}`;
        qs.push(...goldenStages[sid].slice(0, 4));
      }
      const wsId = await registerGoldenWorksheet(page, {
        studentId,
        track: pc.track,
        stageId: null,
        kind: "placement",
        questions: qs,
      });

      await spaNavigate(page, `/worksheets?printIds=${wsId}`);
      await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
      await page.emulateMedia({ media: "print" });

      const typoCheck = await page.evaluate((expCounts) => {
        const pages = Array.from(
          document.querySelectorAll<HTMLElement>('[data-testid="print-page"]'),
        );
        const issues: string[] = [];
        let refNumFont = "";
        let refNumWeight = "";
        let refPromptFont = "";
        let refPromptWeight = "";
        let refHeaderFont = "";

        for (let p = 0; p < pages.length; p += 1) {
          const pageEl = pages[p];
          const header = pageEl.querySelector<HTMLElement>(".print-header");
          if (!header) {
            issues.push(`página ${p + 1}: sem cabeçalho`);
          } else {
            const hf = getComputedStyle(header).fontSize;
            if (!refHeaderFont) refHeaderFont = hf;
            if (hf !== refHeaderFont) {
              issues.push(
                `página ${p + 1}: header fontSize ${hf} != ${refHeaderFont}`,
              );
            }
          }

          const rows = Array.from(
            pageEl.querySelectorAll<HTMLElement>(".print-question"),
          );
          const stackedCells = Array.from(
            pageEl.querySelectorAll<HTMLElement>(".stacked-cell"),
          );
          const longDivCells = Array.from(
            pageEl.querySelectorAll<HTMLElement>(".long-div-cell"),
          );
          const totalOnPage =
            rows.length + stackedCells.length + longDivCells.length;
          if (totalOnPage !== expCounts[p]) {
            issues.push(
              `página ${p + 1}: ${totalOnPage} questões != ${expCounts[p]}`,
            );
          }

          const pr = pageEl.getBoundingClientRect();
          const pcs = getComputedStyle(pageEl);
          const innerLeft = pr.left + Number.parseFloat(pcs.paddingLeft);
          const innerRight = pr.right - Number.parseFloat(pcs.paddingRight);
          const innerTop = pr.top + Number.parseFloat(pcs.paddingTop);
          const innerBottom = pr.bottom - Number.parseFloat(pcs.paddingBottom);
          for (const cell of [...stackedCells, ...longDivCells]) {
            if (cell.scrollWidth > cell.clientWidth + 1) {
              issues.push(
                `página ${p + 1} ${cell.dataset.testid}: scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
              );
            }
            const cr = cell.getBoundingClientRect();
            if (
              cr.left < innerLeft - 1 ||
              cr.right > innerRight + 1 ||
              cr.top < innerTop - 1 ||
              cr.bottom > innerBottom + 1
            ) {
              issues.push(
                `página ${p + 1} ${cell.dataset.testid}: célula fora da área A4`,
              );
            }
          }

          for (const row of rows) {
            const numEl = row.querySelector<HTMLElement>(".print-question-num");
            const promptEl = row.querySelector<HTMLElement>(
              ".print-question-prompt",
            );
            if (numEl) {
              const cs = getComputedStyle(numEl);
              if (!refNumFont) {
                refNumFont = cs.fontSize;
                refNumWeight = cs.fontWeight;
              }
              if (
                cs.fontSize !== refNumFont ||
                cs.fontWeight !== refNumWeight
              ) {
                issues.push(
                  `página ${p + 1}: num ${cs.fontSize}/${cs.fontWeight} != ${refNumFont}/${refNumWeight}`,
                );
              }
            }
            if (promptEl) {
              const cs = getComputedStyle(promptEl);
              if (!refPromptFont) {
                refPromptFont = cs.fontSize;
                refPromptWeight = cs.fontWeight;
              }
              if (
                cs.fontSize !== refPromptFont ||
                cs.fontWeight !== refPromptWeight
              ) {
                issues.push(
                  `página ${p + 1}: prompt ${cs.fontSize}/${cs.fontWeight} != ${refPromptFont}/${refPromptWeight}`,
                );
              }
              for (const part of Array.from(
                promptEl.querySelectorAll<HTMLElement>(
                  ".fraction-whole, .fraction-num, .fraction-den",
                ),
              )) {
                const pcs = getComputedStyle(part);
                if (pcs.fontSize !== cs.fontSize) {
                  issues.push(
                    `página ${p + 1}: algarismo fração ${pcs.fontSize} != prompt ${cs.fontSize}`,
                  );
                }
              }
            }
          }
        }
        return { pageCount: pages.length, issues };
      }, pc.expectedCountsPerPage);

      expect(typoCheck.pageCount).toBe(pc.expectedPages);
      expect(typoCheck.issues).toEqual([]);

      const pdf = await page.pdf({
        preferCSSPageSize: true,
        printBackground: false,
      });
      expect(countPdfPages(pdf), `PDF nivelamento ${pc.track}`).toBe(
        pc.expectedPages,
      );
      const boxes = extractPdfMediaBoxes(pdf);
      expect(boxes.length).toBeGreaterThanOrEqual(1);
      expect(Math.abs(boxes[0].width - A4_WIDTH_PT)).toBeLessThanOrEqual(1);
      expect(Math.abs(boxes[0].height - A4_HEIGHT_PT)).toBeLessThanOrEqual(1);

      await page.emulateMedia({ media: "screen" });
      await spaNavigate(page, "/");
      await expect(page.getByTestId("student-selector-bar")).toBeVisible();
    }

    // (6) Caixas de lacuna >= 12mm x 8mm e alinhamento em todas as questões blank de factors, fractions, decimals e percent
    const blankStages: Array<{ stageId: string; track: Track }> = [
      { stageId: "factors.01", track: "factors" },
      { stageId: "factors.02", track: "factors" },
      { stageId: "fractions.01", track: "fractions" },
      { stageId: "fractions.02", track: "fractions" },
      { stageId: "fractions.09", track: "fractions" },
      { stageId: "decimals.01", track: "decimals" },
      { stageId: "decimals.02", track: "decimals" },
      { stageId: "percent.02", track: "percent" },
      { stageId: "percent.04", track: "percent" },
      { stageId: "percent.11", track: "percent" },
      { stageId: "percent.15", track: "percent" },
    ];

    const blankIds: string[] = [];
    for (const item of blankStages) {
      const id = await registerGoldenWorksheet(page, {
        studentId,
        track: item.track,
        stageId: item.stageId,
        kind: "practice",
        targetMinutes: 7,
        questions: goldenStages[item.stageId],
      });
      blankIds.push(id);
    }

    await spaNavigate(page, `/worksheets?printIds=${blankIds.join(",")}`);
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await page.emulateMedia({ media: "print" });

    const blankReport = await page.evaluate(() => {
      const MM_TO_PX = 96 / 25.4;
      const MIN_W = 12 * MM_TO_PX - 0.5;
      const MIN_H = 8 * MM_TO_PX - 0.5;
      const MIN_BAR_GAP = 1.5 * MM_TO_PX - 0.5;
      const issues: string[] = [];

      const questions = Array.from(
        document.querySelectorAll<HTMLElement>(".print-question-row-blank"),
      );
      if (questions.length !== 11 * 20) {
        issues.push(
          `Esperado 220 questões blank, encontrou ${questions.length}`,
        );
      }

      for (const q of questions) {
        const boxes = Array.from(
          q.querySelectorAll<HTMLElement>('[data-blank-box="true"]'),
        );
        if (boxes.length === 0) {
          issues.push(`Questão ${q.dataset.testid}: sem caixa de lacuna`);
          continue;
        }
        for (const box of boxes) {
          const r = box.getBoundingClientRect();
          if (r.width < MIN_W) {
            issues.push(
              `${q.dataset.testid}: largura caixa ${r.width.toFixed(1)}px < 12mm`,
            );
          }
          if (r.height < MIN_H) {
            issues.push(
              `${q.dataset.testid}: altura caixa ${r.height.toFixed(1)}px < 8mm`,
            );
          }
          const kind = box.dataset.blankKind;
          if (kind === "numerator" || kind === "denominator") {
            const frac = box.closest<HTMLElement>(".fraction-stacked");
            const bar = frac?.querySelector<HTMLElement>(".fraction-bar");
            if (!bar) {
              issues.push(`${q.dataset.testid}: barra de fração ausente`);
            } else {
              const br = bar.getBoundingClientRect();
              const boxCenter = r.left + r.width / 2;
              const barCenter = br.left + br.width / 2;
              if (Math.abs(boxCenter - barCenter) > 1.0) {
                issues.push(
                  `${q.dataset.testid}: caixa não centralizada na barra (${boxCenter.toFixed(1)} vs ${barCenter.toFixed(1)})`,
                );
              }
              const gap =
                kind === "numerator" ? br.top - r.bottom : r.top - br.bottom;
              if (gap < MIN_BAR_GAP) {
                issues.push(
                  `${q.dataset.testid}: folga da barra ${gap.toFixed(1)}px < 1.5mm`,
                );
              }
            }
          }
        }
      }
      return issues;
    });
    expect(blankReport).toEqual([]);

    // (7) Gabarito em A4 retrato sem margem de navegador
    await page.emulateMedia({ media: "screen" });
    await page.getByTestId("close-preview-btn").click();
    await expect(page.getByTestId("worksheets-table")).toBeVisible();
    await page.getByTestId("answer-key-btn-F-0001").click();
    await expect(page.getByTestId("answer-key-doc")).toBeVisible();
    await page.emulateMedia({ media: "print" });
    const akPdf = await page.pdf({
      preferCSSPageSize: true,
      printBackground: false,
    });
    expect(countPdfPages(akPdf)).toBe(1);
    const akBoxes = extractPdfMediaBoxes(akPdf);
    expect(Math.abs(akBoxes[0].width - A4_WIDTH_PT)).toBeLessThanOrEqual(1);
    expect(Math.abs(akBoxes[0].height - A4_HEIGHT_PT)).toBeLessThanOrEqual(1);
    await page.emulateMedia({ media: "screen" });

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });

  test("(2) verifica zero estouro, distância número->conta <= 4mm e scrollWidth <= clientWidth em TODAS as 97 etapas (9 trilhas, incl. powers) e TODAS as 9 folhas de nivelamento", async ({
    page,
  }) => {
    test.setTimeout(120_000);
    const externalRequests: string[] = [];
    const pageErrors: string[] = [];
    page.on("pageerror", (err) => pageErrors.push(err.message));
    page.on("request", (req) => {
      const url = req.url();
      if (
        !url.startsWith("http://localhost:4173") &&
        !url.startsWith("http://127.0.0.1:4173") &&
        !url.startsWith("data:")
      ) {
        externalRequests.push(url);
      }
    });

    const goldenStages = loadAllGoldenStages();
    const studentId = await setupStudentForPrint(page);

    let totalPracticeStagesChecked = 0;
    let totalPlacementTracksChecked = 0;

    for (const track of ALL_TRACKS) {
      const trackStageIds = Object.keys(goldenStages)
        .filter((sid) => sid.startsWith(`${track}.`))
        .sort();
      expect(trackStageIds.length).toBeGreaterThan(0);

      const batchIds: string[] = [];
      for (const stageId of trackStageIds) {
        const id = await registerGoldenWorksheet(page, {
          studentId,
          track,
          stageId,
          kind: "practice",
          targetMinutes: 7,
          questions: goldenStages[stageId],
        });
        batchIds.push(id);
        totalPracticeStagesChecked += 1;
      }

      const placementQs: GoldenQuestion[] = [];
      for (const stageId of trackStageIds) {
        placementQs.push(...goldenStages[stageId].slice(0, 4));
      }
      const plId = await registerGoldenWorksheet(page, {
        studentId,
        track,
        stageId: null,
        kind: "placement",
        questions: placementQs,
      });
      batchIds.push(plId);
      totalPlacementTracksChecked += 1;

      await spaNavigate(page, `/worksheets?printIds=${batchIds.join(",")}`);
      await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
      await page.emulateMedia({ media: "print" });

      const overflowIssues = await page.evaluate((currentTrack) => {
        const TOL = 0.5;
        const MM_TO_PX = 96 / 25.4;
        const MAX_NUM_GAP_PX = 4 * MM_TO_PX + 0.5;
        const issues: string[] = [];
        const pages = Array.from(
          document.querySelectorAll<HTMLElement>('[data-testid="print-page"]'),
        );

        for (const pageEl of pages) {
          const code = pageEl.dataset.worksheetCode ?? "?";
          const pNum = pageEl.dataset.pageNumber ?? "?";
          const pageRect = pageEl.getBoundingClientRect();
          const pageStyle = getComputedStyle(pageEl);
          const padLeft = Number.parseFloat(pageStyle.paddingLeft) || 0;
          const padRight = Number.parseFloat(pageStyle.paddingRight) || 0;
          const padTop = Number.parseFloat(pageStyle.paddingTop) || 0;
          const padBottom = Number.parseFloat(pageStyle.paddingBottom) || 0;
          const innerLeft = pageRect.left + padLeft;
          const innerRight = pageRect.right - padRight;
          const innerTop = pageRect.top + padTop;
          const innerBottom = pageRect.bottom - padBottom;

          const header = pageEl.querySelector<HTMLElement>(".print-header");
          if (header) {
            const hr = header.getBoundingClientRect();
            const isFirstPage = pNum === "1";
            const maxHeaderPx = (isFirstPage ? 30 : 10) * MM_TO_PX + 0.5;
            if (hr.height > maxHeaderPx) {
              issues.push(
                `${currentTrack} ${code} p${pNum}: altura header ${hr.height.toFixed(1)}px > ${isFirstPage ? "30mm" : "10mm"}`,
              );
            }
            if (!isFirstPage) {
              const txt = (header.textContent ?? "").toLowerCase();
              if (!txt.includes("página") || txt.includes("folha")) {
                issues.push(
                  `${currentTrack} ${code} p${pNum}: header compacto inválido ("${txt.trim()}")`,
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
                `${currentTrack} ${code} p${pNum}: header fora da área interna A4`,
              );
            }
          }

          const style = pageEl.dataset.printStyle ?? "horizontal";
          if (
            style === "stacked" ||
            style === "long_division" ||
            style === "mixed"
          ) {
            const cells = Array.from(
              pageEl.querySelectorAll<HTMLElement>(
                ".stacked-cell, .long-div-cell",
              ),
            );
            for (const cell of cells) {
              if (cell.scrollWidth > cell.clientWidth + 1) {
                issues.push(
                  `${currentTrack} ${code} p${pNum} ${cell.dataset.testid}: scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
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
                  `${currentTrack} ${code} p${pNum} ${cell.dataset.testid}: célula ${style} fora da área A4`,
                );
              }
            }
            if (style !== "mixed") {
              continue;
            }
          }

          const rows = Array.from(
            pageEl.querySelectorAll<HTMLElement>(".print-question"),
          );
          for (const row of rows) {
            const numEl = row.querySelector<HTMLElement>(".print-question-num");
            const promptEl = row.querySelector<HTMLElement>(
              ".print-question-prompt",
            );
            if (numEl && promptEl) {
              const gapPx =
                promptEl.getBoundingClientRect().left -
                numEl.getBoundingClientRect().right;
              if (gapPx < 0 || gapPx > MAX_NUM_GAP_PX) {
                issues.push(
                  `${currentTrack} ${code} p${pNum} ${row.dataset.testid}: distância num->conta ${gapPx.toFixed(1)}px > 4mm`,
                );
              }
            }

            const cells = Array.from(row.children) as HTMLElement[];
            for (const cell of cells) {
              if (cell.scrollWidth > cell.clientWidth + 1) {
                issues.push(
                  `${currentTrack} ${code} p${pNum} ${row.dataset.testid} (${cell.className}): scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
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
                  `${currentTrack} ${code} p${pNum} ${row.dataset.testid} (${cell.className}): fora da área A4 [${cr.left.toFixed(1)},${cr.top.toFixed(1)},${cr.right.toFixed(1)},${cr.bottom.toFixed(1)}] vs [${innerLeft.toFixed(1)},${innerTop.toFixed(1)},${innerRight.toFixed(1)},${innerBottom.toFixed(1)}]`,
                );
              }
            }

            const descendants = Array.from(
              row.querySelectorAll<HTMLElement>(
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
                  `${currentTrack} ${code} p${pNum} ${row.dataset.testid} (${el.className}): descendente fora da área A4`,
                );
              }
            }
          }
        }
        return issues;
      }, track);

      expect(overflowIssues, `Estouro na trilha ${track}`).toEqual([]);

      await page.emulateMedia({ media: "screen" });
      await spaNavigate(page, "/");
      await expect(page.getByTestId("student-selector-bar")).toBeVisible();
    }

    expect(totalPracticeStagesChecked).toBe(97);
    expect(totalPlacementTracksChecked).toBe(9);
    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});
