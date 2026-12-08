import { expect, test, type Page } from "@playwright/test";

const A4_WIDTH_PT = 595.28;
const A4_HEIGHT_PT = 841.89;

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

async function setupUnlockedStudent(page: Page) {
  await page.goto("/");
  await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
    timeout: 15_000,
  });
  await page.getByTestId("welcome-create-student-btn").click();
  await page.getByLabel("Nome do aluno").fill("Lucas");
  await page.getByTestId("confirm-create-student-btn").click();
  await expect(page.getByTestId("student-selector-bar")).toBeVisible();

  await page.getByTestId("nav-panel-btn").click();
  await expect(page.getByTestId("pin-setup-form")).toBeVisible();
  await page.getByTestId("setup-pin-input").fill("1357");
  await page.getByTestId("setup-pin-confirm-input").fill("1357");
  await page.getByTestId("setup-pin-submit-btn").click();
  await page.getByTestId("recovery-saved-checkbox").check();
  await page.getByTestId("recovery-continue-btn").click();
  await expect(page.getByTestId("panel-dashboard")).toBeVisible();

  const studentSelect = page.getByTestId("panel-student-select");
  const lucasVal = await studentSelect
    .locator("option", { hasText: "Lucas" })
    .getAttribute("value");
  expect(lucasVal).toBeTruthy();
  await studentSelect.selectOption(lucasVal!);

  for (const track of [
    "factors",
    "fractions",
    "decimals",
    "percent",
    "powers",
  ]) {
    await page.getByTestId(`panel-track-toggle-${track}`).click();
    await expect(page.getByTestId(`panel-track-status-${track}`)).toContainText(
      "Liberada manualmente",
    );
  }

  await page.getByTestId("panel-back-home-btn").click();
  await expect(page.getByTestId("student-selector-bar")).toBeVisible();
}

test.describe("Fase 16 — Folha de Lembretes (A4 Retrato, 1–2 páginas, zero rede)", () => {
  test("omite botão nas 4 trilhas básicas, exibe em Ponto de partida e Gerar folhas nas 5 trilhas com exemplos e gera PDF A4 retrato de 1 a 2 páginas sem estouro", async ({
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

    await setupUnlockedStudent(page);

    // 1. Na Home ("Ponto de partida"): botão ausente nas 4 trilhas básicas e presente nas 5 com exemplos
    for (const basic of [
      "addition",
      "subtraction",
      "multiplication",
      "division",
    ]) {
      await expect(
        page.getByTestId(`placement-reminders-${basic}`),
      ).toHaveCount(0);
    }
    for (const rich of [
      "factors",
      "fractions",
      "decimals",
      "percent",
      "powers",
    ]) {
      await expect(
        page.getByTestId(`placement-reminders-${rich}`),
      ).toBeVisible();
    }

    // 2. Confere @page reminders com margin 0 e A4 portrait
    const remindersRule = await page.evaluate(() => {
      for (const sheet of Array.from(document.styleSheets)) {
        try {
          for (const rule of Array.from(sheet.cssRules)) {
            if (rule.type === CSSRule.PAGE_RULE) {
              const pr = rule as CSSPageRule;
              if (pr.selectorText.includes("reminders")) {
                return {
                  margin: pr.style.margin || pr.style.marginTop,
                  size: pr.style.getPropertyValue("size"),
                };
              }
            }
          }
        } catch {
          // ignore
        }
      }
      return null;
    });
    expect(remindersRule).not.toBeNull();
    expect(
      remindersRule?.margin === "0px" || remindersRule?.margin === "0",
    ).toBe(true);
    expect(remindersRule?.size.toLowerCase()).toContain("a4");
    expect(remindersRule?.size.toLowerCase()).not.toContain("landscape");

    // 3. Abre pela Home ("Ponto de partida") para powers e confere <sup> e √ + PDF 2 páginas A4
    await page.getByTestId("placement-reminders-powers").click();
    await expect(page.getByTestId("reminders-doc")).toBeVisible();
    await expect(page.getByTestId("reminders-page")).toHaveCount(2);
    await expect(
      page.locator('[data-testid="reminders-doc"] sup.math-exp').first(),
    ).toBeVisible();
    await expect(page.getByTestId("reminders-doc")).toContainText("√");

    await page.emulateMedia({ media: "print" });
    const powersPdf = await page.pdf({
      preferCSSPageSize: true,
      printBackground: false,
    });
    expect(countPdfPages(powersPdf)).toBe(2);
    const powBoxes = extractPdfMediaBoxes(powersPdf);
    expect(Math.abs(powBoxes[0].width - A4_WIDTH_PT)).toBeLessThanOrEqual(1);
    expect(Math.abs(powBoxes[0].height - A4_HEIGHT_PT)).toBeLessThanOrEqual(1);
    await page.emulateMedia({ media: "screen" });

    // 4. Em "Gerar folhas": botão ausente nas 4 trilhas básicas e abre prévia + PDF para as 5 trilhas com exemplos
    await page.getByTestId("close-preview-btn").click();
    await page.getByTestId("tab-worksheets-generate").click();

    for (const basic of [
      "addition",
      "subtraction",
      "multiplication",
      "division",
    ]) {
      await page.getByTestId("generate-track-select").selectOption(basic);
      await expect(
        page.getByTestId("generate-print-reminders-btn"),
      ).toHaveCount(0);
    }

    const expectedCases: Array<{
      track: string;
      expectedPages: number;
      expectedStages: number;
    }> = [
      { track: "factors", expectedPages: 1, expectedStages: 8 },
      { track: "fractions", expectedPages: 2, expectedStages: 16 },
      { track: "decimals", expectedPages: 2, expectedStages: 16 },
      { track: "percent", expectedPages: 2, expectedStages: 15 },
      { track: "powers", expectedPages: 2, expectedStages: 12 },
    ];

    for (const item of expectedCases) {
      await page.getByTestId("generate-track-select").selectOption(item.track);
      await expect(
        page.getByTestId("generate-print-reminders-btn"),
      ).toBeVisible();
      await page.getByTestId("generate-print-reminders-btn").click();
      await expect(page.getByTestId("reminders-doc")).toBeVisible();
      await expect(page.getByTestId("reminders-page")).toHaveCount(
        item.expectedPages,
      );
      await expect(
        page.locator('[data-testid="reminders-doc"] .print-reminder-item'),
      ).toHaveCount(item.expectedStages);

      await page.emulateMedia({ media: "print" });
      const overflowIssues = await page.evaluate(() => {
        const issues: string[] = [];
        for (const el of Array.from(
          document.querySelectorAll<HTMLElement>(".print-reminder-item"),
        )) {
          if (el.scrollWidth > el.clientWidth + 1) {
            issues.push(
              `${el.dataset.testid}: scrollWidth ${el.scrollWidth} > clientWidth ${el.clientWidth}`,
            );
          }
        }
        return issues;
      });
      expect(overflowIssues, `overflow em ${item.track}`).toEqual([]);

      const pdf = await page.pdf({
        preferCSSPageSize: true,
        printBackground: false,
      });
      expect(
        countPdfPages(pdf),
        `PDF lembretes ${item.track} deve ter ${item.expectedPages} página(s) A4`,
      ).toBe(item.expectedPages);
      const boxes = extractPdfMediaBoxes(pdf);
      expect(Math.abs(boxes[0].width - A4_WIDTH_PT)).toBeLessThanOrEqual(1);
      expect(Math.abs(boxes[0].height - A4_HEIGHT_PT)).toBeLessThanOrEqual(1);

      await page.emulateMedia({ media: "screen" });
      await page.getByTestId("close-preview-btn").click();
      await page.getByTestId("tab-worksheets-generate").click();
    }

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});
