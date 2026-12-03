import { expect, test, type Page } from "@playwright/test";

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

async function solveBlockByKeyboard(page: Page) {
  await expect(page.getByTestId("block-exercise-view")).toBeVisible();
  const input = page.getByLabel("Sua resposta");
  for (let i = 1; i <= 20; i++) {
    await expect(page.getByText(`${i}/20`)).toBeVisible();
    const promptText = await page.getByTestId("question-prompt").innerText();
    await input.fill(solvePrompt(promptText));
    await input.press("Enter");
  }
  await expect(page.getByTestId("block-result-view")).toBeVisible();
}

test.describe("Fluxo E2E — Alunos, Nivelamento e Sessão Diária (Fase 4)", () => {
  test("cria aluno, faz nivelamento de uma trilha, conclui sessão de 3 blocos pelo teclado, faz Mais um bloco e troca de aluno sem requisições externas", async ({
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

    // 1. Boas-vindas -> Criar aluno "Lucas"
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });
    await expect(
      page.getByRole("banner").getByText("100% offline", { exact: true }),
    ).toBeVisible();

    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Lucas");
    await page.getByLabel("Ano de nascimento (opcional)").fill("2015");
    await page.getByTestId("confirm-create-student-btn").click();

    await expect(page.getByTestId("student-selector-bar")).toBeVisible();
    await expect(page.getByTestId("placement-invite-card")).toBeVisible();

    // 2. Nivelamento de uma trilha (Soma): 5 certas na etapa 01 + 2 pulos na etapa 02 => placed addition.01
    await page.getByTestId("placement-action-addition").click();
    await expect(page).toHaveURL(/\/placement\?/);
    await expect(page.getByTestId("placement-question-view")).toBeVisible();

    // Testa Escape -> Dialog -> Continuar no nivelamento
    await page.keyboard.press("Escape");
    await expect(
      page.getByRole("dialog", { name: "Sair do nivelamento?" }),
    ).toBeVisible();
    await page.getByRole("button", { name: "Continuar" }).click();

    const placementInput = page.getByLabel("Sua resposta");
    for (let i = 0; i < 5; i++) {
      const promptText = await page
        .getByTestId("placement-question-prompt")
        .innerText();
      await placementInput.fill(solvePrompt(promptText));
      await placementInput.press("Enter");
    }
    // 2 pulos encerram o nivelamento
    await page.getByTestId("placement-skip-btn").click();
    await page.getByTestId("placement-skip-btn").click();

    await expect(page.getByTestId("placement-result-view")).toBeVisible();
    await expect(page.getByTestId("placement-result-heading")).toContainText(
      "Vamos começar por aqui: Somas até 5",
    );
    await page.getByTestId("placement-continue-btn").click();
    await expect(page).toHaveURL(/\/$/);

    // 3. Sessão de hoje com 3 blocos pelo teclado
    await expect(page.getByTestId("session-progress-text")).toHaveText(
      "0 de 3 blocos hoje",
    );
    await page.getByTestId("session-start-btn").click();
    await expect(page).toHaveURL(/\/block\?.*mode=session/);

    // Bloco 1/3
    await solveBlockByKeyboard(page);
    await page.getByTestId("result-next-block-btn").click();

    // Bloco 2/3
    await solveBlockByKeyboard(page);
    await page.getByTestId("result-next-block-btn").click();

    // Bloco 3/3 -> tela de parabéns da sessão com streak 1
    await solveBlockByKeyboard(page);
    await expect(page.getByTestId("result-outcome-title")).toHaveText(
      "Sessão de hoje concluída!",
    );
    await expect(page.getByTestId("result-session-streak")).toHaveText(
      "1 dia seguido",
    );
    await page.getByTestId("result-back-btn").click();
    await expect(page).toHaveURL(/\/$/);

    // 4. Conferir streak 1, sessão concluída e acionar "Mais um bloco"
    await expect(page.getByTestId("session-progress-text")).toHaveText(
      "3 de 3 blocos hoje",
    );
    await expect(page.getByTestId("session-streak-text")).toHaveText(
      "1 dia seguido",
    );
    await expect(page.getByTestId("session-completed-panel")).toBeVisible();

    await page.getByTestId("session-one-more-btn").click();
    await solveBlockByKeyboard(page);
    await page.getByTestId("result-back-btn").click();
    await expect(page.getByTestId("session-progress-text")).toHaveText(
      "4 de 3 blocos hoje",
    );

    // 5. Criar segundo aluno e trocar de aluno
    await page.getByTestId("new-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Bia");
    await page.getByTestId("confirm-create-student-btn").click();

    await expect(page.getByTestId("placement-invite-card")).toBeVisible();
    await expect(page.getByTestId("session-progress-text")).toHaveText(
      "0 de 3 blocos hoje",
    );

    // Volta para Lucas e confirma que a sessão concluída de Lucas continua lá
    const select = page.getByTestId("student-select");
    const lucasOptionValue = await select
      .locator("option", { hasText: "Lucas" })
      .getAttribute("value");
    expect(lucasOptionValue).toBeTruthy();
    await select.selectOption(lucasOptionValue!);
    await expect(page.getByTestId("session-progress-text")).toHaveText(
      "4 de 3 blocos hoje",
    );

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});
