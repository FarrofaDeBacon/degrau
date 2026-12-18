import { expect, test } from "@playwright/test";

test.describe("PR B — Cartões da Home (Folha de hoje / PDF), Reuso e Painel (Folhas e blocos por dia)", () => {
  test("cartão gera folha de hoje, reaproveita na 2ª vez, cria nova em Mais opções, exporta PDF e reflete ajustes do Painel sem rede", async ({
    page,
  }) => {
    const externalRequests: string[] = [];
    const pageErrors: string[] = [];

    page.on("request", (req) => {
      const url = req.url();
      if (
        !url.startsWith("http://127.0.0.1") &&
        !url.startsWith("http://localhost") &&
        !url.startsWith("data:") &&
        !url.startsWith("blob:")
      ) {
        externalRequests.push(url);
      }
    });
    page.on("pageerror", (err) => {
      pageErrors.push(err.message);
    });

    // 1. Cria aluno na Home
    await page.goto("/");
    await page.getByTestId("welcome-create-student-btn").click();
    await page.locator("#create-student-name").fill("AlunoFolhaDia");
    await page.locator("#create-student-birth-year").fill("2016");
    await page.getByTestId("confirm-create-student-btn").click();

    // Sem progresso ainda => mensagem calma "Faça o ponto de partida primeiro"
    await expect(page.getByTestId("track-today-plan-addition")).toContainText(
      "Faça o ponto de partida primeiro",
    );
    // Trilha bloqueada (fractions) não tem botões de folha/PDF
    await expect(page.getByTestId("today-sheet-fractions")).toHaveCount(0);
    await expect(page.getByTestId("today-pdf-fractions")).toHaveCount(0);

    // 2. Clica em "Folha de hoje" no cartão de Soma -> abre prévia com 1 folha
    await page.getByTestId("today-sheet-addition").click();
    await expect(page).toHaveURL(/\/worksheets\?printIds=/);
    await expect(page.getByTestId("print-preview-toolbar")).toBeVisible();
    const firstCode = (
      await page.getByTestId("print-short-code").first().innerText()
    ).trim();
    expect(firstCode).toMatch(/^F-\d{4}$/);

    // 3. Volta à Home (navegação SPA preservando estado em memória) e clica em "Folha de hoje" de novo -> REAPROVEITA exatamente a mesma folha
    await page.locator('a[href="/"]').first().click();
    await expect(page.getByTestId("today-sheet-addition")).toBeVisible();
    await page.getByTestId("today-sheet-addition").click();
    await expect(page).toHaveURL(/\/worksheets\?printIds=/);
    await expect(page.getByTestId("print-preview-toolbar")).toBeVisible();
    const reusedCode = (
      await page.getByTestId("print-short-code").first().innerText()
    ).trim();
    expect(reusedCode).toBe(firstCode);

    // 4. Volta à Home, abre "Mais opções" -> "Gerar nova folha" -> cria código diferente
    await page.locator('a[href="/"]').first().click();
    await page
      .getByTestId("track-more-options-addition")
      .locator("summary")
      .click();
    await page.getByTestId("force-new-sheet-addition").click();
    await expect(page).toHaveURL(/\/worksheets\?printIds=/);
    await expect(page.getByTestId("print-preview-toolbar")).toBeVisible();
    const forcedCode = (
      await page.getByTestId("print-short-code").first().innerText()
    ).trim();
    expect(forcedCode).not.toBe(firstCode);

    // 5. Volta à Home e clica em "PDF" no cartão -> banner calmo com Copiar caminho
    await page.locator('a[href="/"]').first().click();
    await page.getByTestId("today-pdf-addition").click();
    await expect(page.getByTestId("home-pdf-saved-banner")).toBeVisible();
    await expect(page.getByTestId("home-pdf-saved-banner")).toContainText(
      /Soma_Nivel01_F-\d{4}\.pdf/,
    );
    await expect(page.getByTestId("home-pdf-copy-path-btn")).toBeVisible();

    // 6. Abre Painel dos pais, cria PIN, ajusta blocos/dia para 4 e define Soma = 0 e Subtração = 2
    await page.getByTestId("nav-panel-btn").click();
    await page.getByTestId("setup-pin-input").fill("1234");
    await page.getByTestId("setup-pin-confirm-input").fill("1234");
    await page.getByTestId("setup-pin-submit-btn").click();
    await page.getByTestId("recovery-saved-checkbox").check();
    await page.getByTestId("recovery-continue-btn").click();

    await page
      .getByTestId("panel-student-select")
      .selectOption({ label: "AlunoFolhaDia" });
    await expect(page.getByTestId("panel-paper-plan-section")).toBeVisible();
    await page.getByTestId("panel-daily-blocks-4").click();
    await expect(page.getByTestId("panel-daily-blocks-4")).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await page.getByTestId("panel-track-sheets-addition").selectOption("0");
    await page.getByTestId("panel-track-sheets-subtraction").selectOption("2");

    // 7. Volta à Home e confirma os reflexos nos cartões
    await page.locator('a[href="/"]').first().click();
    await expect(page.getByTestId("track-today-plan-addition")).toContainText(
      "Sem folha hoje (definido pelos pais)",
    );
    await expect(page.getByTestId("today-sheet-addition")).toContainText(
      "Imprimir 1 extra",
    );
    await expect(
      page.getByTestId("track-today-plan-subtraction"),
    ).toContainText("Hoje: 2 folhas");

    expect(externalRequests).toEqual([]);
    expect(pageErrors).toEqual([]);
  });
});
