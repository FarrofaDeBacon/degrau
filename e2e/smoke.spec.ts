import { expect, test } from "@playwright/test";

function solvePrompt(prompt: string): string {
  const parts = prompt.trim().split(" ");
  const a = Number(parts[0]);
  const op = parts[1];
  const b = Number(parts[2]);
  if (op === "+") return String(a + b);
  if (op === "\u2212") return String(a - b);
  if (op === "\u00D7") return String(a * b);
  const q = Math.floor(a / b);
  const r = a % b;
  return r === 0 ? String(q) : `${q} r ${r}`;
}

test.describe("Fluxo E2E — Degrau Modo Tela (Fase 3)", () => {
  test("cria aluno, escolhe trilha, resolve bloco de 20 questões pelo teclado, confere resultado e volta com progresso atualizado sem requisições externas", async ({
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

    await expect(
      page.getByRole("heading", {
        name: "Escolha o aluno e comece um bloco",
      }),
    ).toBeVisible({ timeout: 15_000 });
    await expect(page.getByText("100% offline", { exact: true })).toBeVisible();

    // Alterna tema claro <-> escuro
    const themeButton = page.getByTestId("theme-toggle-btn");
    await themeButton.click();
    await expect(page.locator("html")).toHaveClass(/dark/);
    await themeButton.click();
    await expect(page.locator("html")).not.toHaveClass(/dark/);

    // 1. Criar aluno
    await page.getByLabel("Nome do novo aluno").fill("Lucas");
    await page.getByRole("button", { name: "Criar aluno" }).click();
    await expect(page.getByTestId("track-stage-addition")).toHaveText(
      "Somas até 5",
    );

    // 2. Escolher trilha Soma e iniciar bloco
    await page.getByTestId("start-track-addition").click();
    await expect(page).toHaveURL(/\/block\?/);
    await expect(page.getByTestId("block-exercise-view")).toBeVisible();
    await expect(page.getByText("1/20")).toBeVisible();

    // 3. Testar Escape -> Dialog de saída -> Continuar bloco
    await page.keyboard.press("Escape");
    await expect(
      page.getByRole("dialog", { name: "Sair do bloco?" }),
    ).toBeVisible();
    await expect(
      page.getByText("O progresso deste bloco não será salvo."),
    ).toBeVisible();
    await page.getByRole("button", { name: "Continuar bloco" }).click();
    await expect(
      page.getByRole("dialog", { name: "Sair do bloco?" }),
    ).toBeHidden();

    // 4. Responder 19 questões corretamente pelo teclado físico (Enter confirma) e pular 1 (95% => Advance)
    const input = page.getByLabel("Sua resposta");
    for (let i = 1; i <= 20; i++) {
      await expect(page.getByText(`${i}/20`)).toBeVisible();
      if (i === 20) {
        await page.getByTestId("block-skip-btn").click();
      } else {
        const promptText = await page
          .getByTestId("question-prompt")
          .innerText();
        const answer = solvePrompt(promptText);
        await input.fill(answer);
        await input.press("Enter");
      }
    }

    // 5. Conferir tela de resultado + "Ver respostas" (somente a questão pulada)
    await expect(page.getByTestId("block-result-view")).toBeVisible();
    await expect(page.getByTestId("result-accuracy")).toHaveText("95%");
    await expect(page.getByTestId("result-next-stage")).toHaveText(
      "Somas até 10",
    );

    await page.getByTestId("toggle-review-btn").click();
    await expect(page.getByTestId("result-review-list")).toBeVisible();
    await expect(page.getByText("Questão pulada")).toBeVisible();

    // 6. Voltar ao início e confirmar progresso atualizado para "Somas até 10"
    await page.getByTestId("result-back-btn").click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.getByTestId("track-stage-addition")).toHaveText(
      "Somas até 10",
    );

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});
