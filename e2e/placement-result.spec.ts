import { expect, test } from "@playwright/test";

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

test.describe("Resultado do nivelamento (ADR-0017)", () => {
  test("corrige nivelamento com Parou aqui, abre resultado, exibe link na Home e no Painel e imprime PDF A4 em 1 página sem rede", async ({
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

    // 1. Cria aluno na Home
    await page.goto("/");
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Bernardo");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("student-selector-bar")).toBeVisible();

    // 2. Gera folha de nivelamento de Soma no papel
    await page.getByTestId("placement-paper-addition").click();
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await page.getByTestId("close-preview-btn").click();
    await expect(page.getByTestId("worksheets-table")).toBeVisible();

    // 3. Abre correção da folha F-0001
    await page.getByTestId("grade-btn-F-0001").click();
    await expect(page.getByTestId("worksheet-grade-form")).toBeVisible();

    // Alterna para modo Marcar: marca 1..4 certas, 5 errada, Parou aqui na 5
    await page.getByTestId("grade-mode-marks").click();
    await expect(page.getByTestId("grade-marks-grid")).toBeVisible();
    for (let pos = 1; pos <= 4; pos += 1) {
      await page.getByTestId(`grade-mark-ok-${pos}`).click();
    }
    await page.getByTestId("grade-mark-err-5").click();
    await page.getByTestId("grade-stop-here-5").click();
    await expect(page.getByTestId("grade-stopped-summary")).toBeVisible();

    await page.getByTestId("grade-submit-btn").click();
    await page.getByTestId("confirm-grade-submit-btn").click();
    await expect(page.getByTestId("grade-placement-result-view")).toBeVisible();

    // 4. Botão "Ver detalhes" abre a tela Resultado do nivelamento
    await page.getByTestId("grade-placement-details-btn").click();
    await expect(page.getByTestId("placement-result-view")).toBeVisible();
    await expect(page.getByTestId("placement-result-title")).toContainText(
      "Resultado do nivelamento — Soma",
    );
    await expect(
      page.getByTestId("placement-result-starting-point"),
    ).toContainText("Ponto de partida: etapa 1");
    await expect(
      page.getByTestId("placement-stage-badge-addition.01"),
    ).toContainText("dominada");
    await expect(
      page.getByTestId("placement-stage-badge-addition.02"),
    ).toContainText("para treinar");
    await expect(
      page.getByTestId("placement-stage-stopped-addition.02"),
    ).toContainText("parou aqui");
    await expect(page.getByTestId("placement-review-wrong-list")).toBeVisible();
    await expect(
      page.getByTestId("placement-review-not-done-list"),
    ).toBeVisible();

    // 5. Confere @page placementresult com margin 0 e PDF A4 com 1 página exata
    const pageRule = await page.evaluate(() => {
      for (const sheet of Array.from(document.styleSheets)) {
        try {
          for (const rule of Array.from(sheet.cssRules)) {
            if (rule.type === CSSRule.PAGE_RULE) {
              const pr = rule as CSSPageRule;
              if (pr.selectorText.includes("placementresult")) {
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
    expect(pageRule).not.toBeNull();
    expect(pageRule?.margin === "0px" || pageRule?.margin === "0").toBe(true);
    expect(pageRule?.size.toLowerCase()).toContain("a4");

    await page.emulateMedia({ media: "print" });
    const pdf = await page.pdf({
      preferCSSPageSize: true,
      printBackground: false,
    });
    expect(countPdfPages(pdf)).toBe(1);
    const boxes = extractPdfMediaBoxes(pdf);
    expect(boxes.length).toBeGreaterThanOrEqual(1);
    expect(Math.abs(boxes[0].width - A4_WIDTH_PT)).toBeLessThanOrEqual(1);
    expect(Math.abs(boxes[0].height - A4_HEIGHT_PT)).toBeLessThanOrEqual(1);
    await page.emulateMedia({ media: "screen" });

    // 6. Em "Ver folhas", botão "Ver resultado" abre o mesmo resultado
    await page.getByTestId("placement-result-back-btn").click();
    await expect(
      page.getByTestId("view-placement-result-btn-F-0001"),
    ).toBeVisible();
    await page.getByTestId("view-placement-result-btn-F-0001").click();
    await expect(page.getByTestId("placement-result-view")).toBeVisible();

    // 7. Na Home (navegação SPA preserva o estado em memória do mock DEV), cartão da trilha mostra "Ponto de partida em dd/mm" + link "Ver nivelamento"
    await page.locator('header a[href="/"]').click();
    await expect(
      page.getByTestId("track-placement-summary-addition"),
    ).toContainText("Ponto de partida em");
    await page.getByTestId("track-view-placement-addition").click();
    await expect(page.getByTestId("placement-result-view")).toBeVisible();

    // 8. No Painel dos pais (com PIN), link "Ver nivelamento" abre /panel/placement e respeita bloqueio
    await page.getByTestId("nav-panel-btn").click();
    await expect(page.getByTestId("pin-setup-form")).toBeVisible();
    await page.getByTestId("setup-pin-input").fill("2468");
    await page.getByTestId("setup-pin-confirm-input").fill("2468");
    await page.getByTestId("setup-pin-submit-btn").click();
    await page.getByTestId("recovery-saved-checkbox").check();
    await page.getByTestId("recovery-continue-btn").click();
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();

    const studentSelect = page.getByTestId("panel-student-select");
    const bernardoVal = await studentSelect
      .locator("option", { hasText: "Bernardo" })
      .getAttribute("value");
    expect(bernardoVal).toBeTruthy();
    await studentSelect.selectOption(bernardoVal!);

    await expect(
      page.getByTestId("panel-view-placement-addition"),
    ).toBeVisible();
    await page.getByTestId("panel-view-placement-addition").click();
    await expect(page.getByTestId("placement-result-view")).toBeVisible();

    // Volta ao painel, bloqueia e volta ao histórico (/panel/placement) -> bloqueado
    await page.getByTestId("placement-result-back-btn").click();
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();
    await page.getByTestId("panel-lock-btn").click();
    await expect(page.getByTestId("pin-unlock-gate")).toBeVisible();

    await page.goBack();
    await expect(
      page.getByTestId("panel-placement-locked-state"),
    ).toBeVisible();

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});
