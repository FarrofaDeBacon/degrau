import { expect, test } from "@playwright/test";

test.describe("Smoke E2E — Degrau (Fase 0)", () => {
  test("carrega app shell em pt-BR, alterna tema, testa componentes base e não faz requisições externas", async ({
    page,
  }) => {
    const externalRequests: string[] = [];
    const pageErrors: string[] = [];
    page.on("pageerror", (err) => {
      pageErrors.push(err.message);
    });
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

    await page.goto("/");
    expect(pageErrors).toEqual([]);

    await expect(
      page.getByRole("heading", {
        name: "Base pronta para construir os degraus",
      }),
    ).toBeVisible({ timeout: 15_000 });
    await expect(page.getByTestId("db-status")).toHaveText("Pronto");
    await expect(page.getByText("100% offline", { exact: true })).toBeVisible();

    // Alterna tema claro <-> escuro
    const themeButton = page.getByTestId("theme-toggle-btn");
    await themeButton.click();
    await expect(page.locator("html")).toHaveClass(/dark/);
    await themeButton.click();
    await expect(page.locator("html")).not.toHaveClass(/dark/);

    // Testa NumericInput + confirmação via Enter + Toast + atualização da barra de progresso
    const input = page.getByLabel("Resposta numérica de exemplo");
    await input.fill("42");
    await input.press("Enter");
    await expect(
      page.getByText("Número 42 recebido com sucesso."),
    ).toBeVisible();
    await expect(page.getByText("8 de 20")).toBeVisible();

    // Testa Dialog acessível + fechamento por Escape
    await page.getByRole("button", { name: "Abrir aviso" }).click();
    await expect(
      page.getByRole("dialog", { name: "Tudo certo com a fundação" }),
    ).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(
      page.getByRole("dialog", { name: "Tudo certo com a fundação" }),
    ).toBeHidden();

    // Garante 100% offline (nenhuma requisição externa)
    expect(externalRequests).toEqual([]);
  });
});
