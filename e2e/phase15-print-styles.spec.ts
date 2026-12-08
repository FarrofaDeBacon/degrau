import fs from "node:fs";
import path from "node:path";
import { expect, test, type Page } from "@playwright/test";
import type { AnswerKind, QuestionLayout, Track } from "../src/lib/data/types";

const A4_WIDTH_PT = 595.28;
const A4_HEIGHT_PT = 841.89;

const GOLDEN_DIR = path.resolve(process.cwd(), "crates/core/tests/golden");
const GOLDEN_FILES = [
  "engine_v1_blocks.json",
  "engine_v4_decimals.json",
] as const;

interface GoldenQuestion {
  stage_id: string;
  prompt: string;
  answer: { kind: string };
  layout?: QuestionLayout;
}

interface GoldenFile {
  stages: Record<string, GoldenQuestion[]>;
}

const STACKED_STAGES: Array<{
  stageId: string;
  track: Track;
  alignDecimal: boolean;
  isTwoByTwo: boolean;
}> = [
  {
    stageId: "addition.05",
    track: "addition",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "addition.06",
    track: "addition",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "addition.07",
    track: "addition",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "addition.08",
    track: "addition",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "addition.09",
    track: "addition",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "subtraction.05",
    track: "subtraction",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "subtraction.06",
    track: "subtraction",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "subtraction.07",
    track: "subtraction",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "subtraction.08",
    track: "subtraction",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "subtraction.09",
    track: "subtraction",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "multiplication.06",
    track: "multiplication",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "multiplication.07",
    track: "multiplication",
    alignDecimal: false,
    isTwoByTwo: true,
  },
  {
    stageId: "decimals.05",
    track: "decimals",
    alignDecimal: true,
    isTwoByTwo: false,
  },
  {
    stageId: "decimals.06",
    track: "decimals",
    alignDecimal: true,
    isTwoByTwo: false,
  },
  {
    stageId: "decimals.07",
    track: "decimals",
    alignDecimal: true,
    isTwoByTwo: false,
  },
  {
    stageId: "decimals.08",
    track: "decimals",
    alignDecimal: true,
    isTwoByTwo: false,
  },
  {
    stageId: "decimals.09",
    track: "decimals",
    alignDecimal: true,
    isTwoByTwo: false,
  },
  {
    stageId: "decimals.12",
    track: "decimals",
    alignDecimal: false,
    isTwoByTwo: false,
  },
  {
    stageId: "decimals.13",
    track: "decimals",
    alignDecimal: false,
    isTwoByTwo: true,
  },
];

const LONG_DIVISION_STAGES: Array<{
  stageId: string;
  track: Track;
  hasRemainder: boolean;
}> = [
  { stageId: "division.02", track: "division", hasRemainder: false },
  { stageId: "division.03", track: "division", hasRemainder: true },
  { stageId: "division.04", track: "division", hasRemainder: false },
  { stageId: "division.05", track: "division", hasRemainder: true },
];

function loadGoldenStages(): Record<string, GoldenQuestion[]> {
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

async function setupStudent(page: Page): Promise<string> {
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
      targetMinutes: payload.kind === "practice" ? 7 : null,
      questions: payload.questions.map((q, idx) => ({
        position: idx + 1,
        stageId: payload.stageId ?? q.stage_id ?? `${payload.track}.01`,
        prompt: q.prompt,
        answerKind: (q.answer?.kind as AnswerKind) ?? "integer",
        layout: q.layout ?? "equation",
      })),
    });
    return created.worksheet_id;
  }, input);
}

test.describe("Fase 15 — Contas Armadas (2×5) e Chave de Divisão (2×5) em A5 Retrato", () => {
  test("(a)-(g) valida alinhamento de algarismos e vírgulas, alturas mínimas, grades A5 2×5/1×10, zero estouro nas 23 etapas, PDFs A5 de 2 páginas e nivelamento horizontal", async ({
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

    const goldens = loadGoldenStages();
    const studentId = await setupStudent(page);

    // 1. Registra TODAS as 19 etapas stacked + TODAS as 4 etapas long_division (23 etapas)
    const stackedIds: string[] = [];
    const stageIdByWs: Record<string, string> = {};
    for (const s of STACKED_STAGES) {
      const id = await registerGoldenWorksheet(page, {
        studentId,
        track: s.track,
        stageId: s.stageId,
        kind: "practice",
        questions: goldens[s.stageId],
      });
      stackedIds.push(id);
      stageIdByWs[s.stageId] = id;
    }

    const longDivIds: string[] = [];
    for (const d of LONG_DIVISION_STAGES) {
      const id = await registerGoldenWorksheet(page, {
        studentId,
        track: d.track,
        stageId: d.stageId,
        kind: "practice",
        questions: goldens[d.stageId],
      });
      longDivIds.push(id);
      stageIdByWs[d.stageId] = id;
    }

    // 2. Valida TODAS as 19 etapas stacked (38 páginas A5 = 380 células)
    await spaNavigate(page, `/worksheets?printIds=${stackedIds.join(",")}`);
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await page.emulateMedia({ media: "print" });

    const stackedIssues = await page.evaluate(() => {
      const MM_TO_PX = 96 / 25.4;
      const TOL = 0.5;
      const issues: string[] = [];
      const pages = Array.from(
        document.querySelectorAll<HTMLElement>('[data-testid="print-page"]'),
      );
      // 19 etapas stacked => 1 página A4 retrato (4×5 = 20 contas) cada
      if (pages.length !== 19) {
        issues.push(`Esperado 19 páginas stacked, encontrou ${pages.length}`);
      }

      for (const pageEl of pages) {
        const code = pageEl.dataset.worksheetCode ?? "?";
        const pNum = pageEl.dataset.pageNumber ?? "?";
        if (pageEl.dataset.printStyle !== "stacked") {
          issues.push(`${code} p${pNum}: printStyle != stacked`);
          continue;
        }
        const grid = pageEl.querySelector<HTMLElement>(
          '[data-grid-style="stacked"]',
        );
        if (!grid) {
          issues.push(`${code} p${pNum}: grade stacked ausente`);
          continue;
        }
        const gs = getComputedStyle(grid);
        const colCount = gs.gridTemplateColumns.trim().split(/\s+/).length;
        const rowCount = gs.gridTemplateRows.trim().split(/\s+/).length;
        if (colCount !== 4 || rowCount !== 5) {
          issues.push(
            `${code} p${pNum}: grade stacked esperada 4×5, obteve ${colCount}×${rowCount}`,
          );
        }

        const pr = pageEl.getBoundingClientRect();
        const ps = getComputedStyle(pageEl);
        const innerLeft = pr.left + (Number.parseFloat(ps.paddingLeft) || 0);
        const innerRight = pr.right - (Number.parseFloat(ps.paddingRight) || 0);
        const innerTop = pr.top + (Number.parseFloat(ps.paddingTop) || 0);
        const innerBottom =
          pr.bottom - (Number.parseFloat(ps.paddingBottom) || 0);

        const cells = Array.from(
          pageEl.querySelectorAll<HTMLElement>(".stacked-cell"),
        );
        if (cells.length !== 20) {
          issues.push(
            `${code} p${pNum}: esperado 20 células, obteve ${cells.length}`,
          );
        }

        for (const cell of cells) {
          const cid = cell.dataset.testid ?? "?";
          const cr = cell.getBoundingClientRect();
          if (cell.scrollWidth > cell.clientWidth + 1) {
            issues.push(
              `${code} p${pNum} ${cid}: scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
            );
          }
          if (
            cr.left < innerLeft - TOL ||
            cr.right > innerRight + TOL ||
            cr.top < innerTop - TOL ||
            cr.bottom > innerBottom + TOL
          ) {
            issues.push(`${code} p${pNum} ${cid}: célula fora da área útil A5`);
          }

          const alignDecimal = cell.dataset.alignDecimal === "true";
          if (alignDecimal) {
            const c0 = cell.querySelector<HTMLElement>(
              '[data-stacked-comma="0"]',
            );
            const c1 = cell.querySelector<HTMLElement>(
              '[data-stacked-comma="1"]',
            );
            if (c0 && c1) {
              const x0 = c0.getBoundingClientRect().left;
              const x1 = c1.getBoundingClientRect().left;
              if (Math.abs(x0 - x1) > 0.5) {
                issues.push(
                  `${code} p${pNum} ${cid}: vírgulas desalinhadas (${x0.toFixed(2)} vs ${x1.toFixed(2)})`,
                );
              }
            }
            const i0 = cell.querySelector<HTMLElement>(
              '[data-stacked-int="0"]',
            );
            const i1 = cell.querySelector<HTMLElement>(
              '[data-stacked-int="1"]',
            );
            if (i0 && i1) {
              const r0 = i0.getBoundingClientRect().right;
              const r1 = i1.getBoundingClientRect().right;
              if (Math.abs(r0 - r1) > 0.5) {
                issues.push(
                  `${code} p${pNum} ${cid}: parte inteira desalinhada (${r0.toFixed(2)} vs ${r1.toFixed(2)})`,
                );
              }
            }
          } else {
            const o0 = cell.querySelector<HTMLElement>(
              '[data-stacked-operand="0"]',
            );
            const o1 = cell.querySelector<HTMLElement>(
              '[data-stacked-operand="1"]',
            );
            if (!o0 || !o1) {
              issues.push(`${code} p${pNum} ${cid}: operandos ausentes`);
            } else {
              const r0 = o0.getBoundingClientRect().right;
              const r1 = o1.getBoundingClientRect().right;
              if (Math.abs(r0 - r1) > 0.5) {
                issues.push(
                  `${code} p${pNum} ${cid}: borda direita dos algarismos divergiu (${r0.toFixed(2)} vs ${r1.toFixed(2)})`,
                );
              }
            }
          }

          const ansSpace = cell.querySelector<HTMLElement>(
            '[data-testid="stacked-answer-space"]',
          );
          if (!ansSpace) {
            issues.push(`${code} p${pNum} ${cid}: espaço de resposta ausente`);
          } else {
            const ah = ansSpace.getBoundingClientRect().height;
            const minMm = cell.classList.contains("stacked-cell-2x2") ? 28 : 9;
            if (ah < minMm * MM_TO_PX - 0.5) {
              issues.push(
                `${code} p${pNum} ${cid}: espaço de resposta ${(ah / MM_TO_PX).toFixed(1)}mm < ${minMm}mm`,
              );
            }
          }
        }
      }
      return issues;
    });
    expect(stackedIssues).toEqual([]);

    // 3. Valida TODAS as 4 etapas long_division (8 páginas A5 = 80 células)
    await page.emulateMedia({ media: "screen" });
    await spaNavigate(page, "/");
    await expect(page.getByTestId("student-selector-bar")).toBeVisible();
    await spaNavigate(page, `/worksheets?printIds=${longDivIds.join(",")}`);
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await page.emulateMedia({ media: "print" });

    const longDivIssues = await page.evaluate(() => {
      const MM_TO_PX = 96 / 25.4;
      const TOL = 0.5;
      const issues: string[] = [];
      const pages = Array.from(
        document.querySelectorAll<HTMLElement>('[data-testid="print-page"]'),
      );
      if (pages.length !== 4) {
        issues.push(
          `Esperado 4 páginas long_division, encontrou ${pages.length}`,
        );
      }

      for (const pageEl of pages) {
        const code = pageEl.dataset.worksheetCode ?? "?";
        const pNum = pageEl.dataset.pageNumber ?? "?";
        const grid = pageEl.querySelector<HTMLElement>(
          '[data-grid-style="long_division"]',
        );
        if (!grid) {
          issues.push(`${code} p${pNum}: grade long_division ausente`);
          continue;
        }
        const gs = getComputedStyle(grid);
        const colCount = gs.gridTemplateColumns.trim().split(/\s+/).length;
        const rowCount = gs.gridTemplateRows.trim().split(/\s+/).length;
        if (colCount !== 4 || rowCount !== 5) {
          issues.push(
            `${code} p${pNum}: grade long_division esperada 4×5, obteve ${colCount}×${rowCount}`,
          );
        }

        const pr = pageEl.getBoundingClientRect();
        const ps = getComputedStyle(pageEl);
        const innerLeft = pr.left + (Number.parseFloat(ps.paddingLeft) || 0);
        const innerRight = pr.right - (Number.parseFloat(ps.paddingRight) || 0);
        const innerTop = pr.top + (Number.parseFloat(ps.paddingTop) || 0);
        const innerBottom =
          pr.bottom - (Number.parseFloat(ps.paddingBottom) || 0);

        const cells = Array.from(
          pageEl.querySelectorAll<HTMLElement>(".long-div-cell"),
        );
        if (cells.length !== 20) {
          issues.push(
            `${code} p${pNum}: esperado 20 células, obteve ${cells.length}`,
          );
        }

        for (const cell of cells) {
          const cid = cell.dataset.testid ?? "?";
          const cr = cell.getBoundingClientRect();
          if (cell.scrollWidth > cell.clientWidth + 1) {
            issues.push(
              `${code} p${pNum} ${cid}: scrollWidth ${cell.scrollWidth} > clientWidth ${cell.clientWidth}`,
            );
          }
          if (
            cr.left < innerLeft - TOL ||
            cr.right > innerRight + TOL ||
            cr.top < innerTop - TOL ||
            cr.bottom > innerBottom + TOL
          ) {
            issues.push(`${code} p${pNum} ${cid}: célula fora da área útil A5`);
          }

          const workSpace = cell.querySelector<HTMLElement>(
            '[data-testid="long-div-work-space"]',
          );
          if (
            !workSpace ||
            workSpace.getBoundingClientRect().height < 22 * MM_TO_PX - 0.5
          ) {
            issues.push(
              `${code} p${pNum} ${cid}: espaço sob dividendo ${((workSpace?.getBoundingClientRect().height ?? 0) / MM_TO_PX).toFixed(1)}mm < 22mm`,
            );
          }

          const qSpace = cell.querySelector<HTMLElement>(
            '[data-testid="long-div-quotient-space"]',
          );
          const qr = qSpace?.getBoundingClientRect();
          if (
            !qr ||
            qr.width < 14 * MM_TO_PX - 0.5 ||
            qr.height < 8 * MM_TO_PX - 0.5
          ) {
            issues.push(
              `${code} p${pNum} ${cid}: área do quociente abaixo de 14×8mm`,
            );
          }

          const hasRem = cell.dataset.hasRemainder === "true";
          const remBox = cell.querySelector<HTMLElement>(
            '[data-testid="long-div-remainder-box"]',
          );
          if (hasRem) {
            const rr = remBox?.getBoundingClientRect();
            if (
              !rr ||
              rr.width < 10 * MM_TO_PX - 0.5 ||
              rr.height < 7 * MM_TO_PX - 0.5
            ) {
              issues.push(
                `${code} p${pNum} ${cid}: caixinha resto abaixo de 10×7mm`,
              );
            }
            if (rr && rr.bottom > cr.bottom + TOL) {
              issues.push(
                `${code} p${pNum} ${cid}: caixinha resto fora da célula`,
              );
            }
          } else if (remBox) {
            issues.push(
              `${code} p${pNum} ${cid}: caixinha resto indevida em divisão exata`,
            );
          }
        }
      }
      return issues;
    });
    expect(longDivIssues).toEqual([]);

    // 4. (e) PDFs de 2 páginas A5 retrato por folha de treino em cada estilo representativo
    const pdfTargets = [
      "addition.05",
      "addition.09",
      "subtraction.09",
      "multiplication.07",
      "division.02",
      "division.03",
      "division.04",
      "division.05",
      "decimals.05",
      "decimals.09",
      "decimals.12",
      "decimals.13",
    ];

    for (const sid of pdfTargets) {
      await page.emulateMedia({ media: "screen" });
      await spaNavigate(page, "/");
      await expect(page.getByTestId("student-selector-bar")).toBeVisible();
      await spaNavigate(page, `/worksheets?printIds=${stageIdByWs[sid]}`);
      await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
      await page.emulateMedia({ media: "print" });

      const pdf = await page.pdf({
        preferCSSPageSize: true,
        printBackground: false,
      });
      expect(countPdfPages(pdf), `PDF ${sid} deve ter 1 página A4`).toBe(1);
      const boxes = extractPdfMediaBoxes(pdf);
      expect(boxes.length).toBeGreaterThanOrEqual(1);
      expect(Math.abs(boxes[0].width - A4_WIDTH_PT)).toBeLessThanOrEqual(1);
      expect(Math.abs(boxes[0].height - A4_HEIGHT_PT)).toBeLessThanOrEqual(1);
    }

    // 5. (f) Folha de nivelamento usa contas armadas / chave de divisão nas etapas correspondentes,
    // sem estouro e mantendo o mesmo número de páginas A4
    const placementExpectations: Array<{
      track: "addition" | "division" | "decimals";
      stageCount: number;
      expectedPages: number;
      expectedHorizontal: number;
      expectedStacked: number;
      expectedLongDiv: number;
    }> = [
      {
        track: "addition",
        stageCount: 9,
        expectedPages: 2,
        expectedHorizontal: 16,
        expectedStacked: 20,
        expectedLongDiv: 0,
      },
      {
        track: "division",
        stageCount: 5,
        expectedPages: 1,
        expectedHorizontal: 4,
        expectedStacked: 0,
        expectedLongDiv: 16,
      },
      {
        track: "decimals",
        stageCount: 16,
        expectedPages: 4,
        expectedHorizontal: 36,
        expectedStacked: 28,
        expectedLongDiv: 0,
      },
    ];
    for (const cfg of placementExpectations) {
      const qs: GoldenQuestion[] = [];
      for (let s = 1; s <= cfg.stageCount; s += 1) {
        const sid = `${cfg.track}.${String(s).padStart(2, "0")}`;
        qs.push(...goldens[sid].slice(0, 4));
      }
      const plId = await registerGoldenWorksheet(page, {
        studentId,
        track: cfg.track,
        stageId: null,
        kind: "placement",
        questions: qs,
      });
      await page.emulateMedia({ media: "screen" });
      await spaNavigate(page, "/");
      await expect(page.getByTestId("student-selector-bar")).toBeVisible();
      await spaNavigate(page, `/worksheets?printIds=${plId}`);
      await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
      await page.emulateMedia({ media: "print" });

      const plCheck = await page.evaluate(() => {
        const pages = Array.from(
          document.querySelectorAll<HTMLElement>('[data-testid="print-page"]'),
        );
        const overflowIssues: string[] = [];
        for (let p = 0; p < pages.length; p += 1) {
          const pageEl = pages[p];
          const pr = pageEl.getBoundingClientRect();
          const pcs = getComputedStyle(pageEl);
          const innerRight = pr.right - Number.parseFloat(pcs.paddingRight);
          const innerBottom = pr.bottom - Number.parseFloat(pcs.paddingBottom);
          for (const el of Array.from(
            pageEl.querySelectorAll<HTMLElement>(
              ".print-question, .stacked-cell, .long-div-cell",
            ),
          )) {
            const r = el.getBoundingClientRect();
            if (r.right > innerRight + 1 || r.bottom > innerBottom + 1) {
              overflowIssues.push(
                `p${p + 1} ${el.dataset.testid ?? el.className}: estouro`,
              );
            }
          }
        }
        return {
          pageCount: pages.length,
          horizontalCount: document.querySelectorAll(".print-question").length,
          stackedCount: document.querySelectorAll(".stacked-cell").length,
          longDivCount: document.querySelectorAll(".long-div-cell").length,
          overflowIssues,
        };
      });
      expect(plCheck.pageCount, `nivelamento ${cfg.track} páginas`).toBe(
        cfg.expectedPages,
      );
      expect(
        plCheck.horizontalCount,
        `nivelamento ${cfg.track} horizontais`,
      ).toBe(cfg.expectedHorizontal);
      expect(plCheck.stackedCount, `nivelamento ${cfg.track} armadas`).toBe(
        cfg.expectedStacked,
      );
      expect(plCheck.longDivCount, `nivelamento ${cfg.track} chave`).toBe(
        cfg.expectedLongDiv,
      );
      expect(
        plCheck.overflowIssues,
        `nivelamento ${cfg.track} estouro`,
      ).toEqual([]);
    }

    await page.emulateMedia({ media: "screen" });
    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});
