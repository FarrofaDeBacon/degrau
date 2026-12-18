import { expect, test } from "@playwright/test";

test.describe("PR A — Exportação PDF, Tempo na Correção e Campos [quociente] r [resto]", () => {
  test("configura pasta de PDF, exporta folha e gabarito separados, corrige division.03 com campos separados e grava tempo opcional no nivelamento sem rede", async ({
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

    // 2. Em Configurações, verifica seção PDFs e altera pasta
    await page.getByTestId("nav-settings-btn").click();
    await expect(page.getByTestId("settings-pdf-section")).toBeVisible();
    await expect(page.getByTestId("settings-pdf-folder-path")).toContainText(
      "Ainda não escolhida",
    );
    await page.getByTestId("settings-choose-pdf-folder-btn").click();
    await expect(page.getByTestId("settings-pdf-folder-path")).toContainText(
      "C:\\Degrau-PDFs",
    );
    await expect(
      page.getByTestId("settings-copy-pdf-folder-btn"),
    ).toBeVisible();

    // 3. Gera 2 folhas de division.03 (divisão com resto)
    await page.locator('header a[href="/"]').click();
    await page.getByTestId("home-generate-worksheets-btn").click();
    await page.getByTestId("generate-track-select").selectOption("division");
    await page.getByTestId("generate-stage-select").selectOption("division.03");
    await page.getByTestId("generate-count-select").selectOption("2");
    await page.getByTestId("generate-and-print-btn").click();
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();

    // 4. Salvar PDF na prévia de impressão (1 arquivo por folha)
    await page.getByTestId("save-pdf-preview-btn").click();
    await expect(page.getByTestId("pdf-saved-banner")).toContainText(
      "Divisao_Nivel03_F-0001.pdf",
    );
    await expect(page.getByTestId("pdf-saved-banner")).toContainText(
      "Divisao_Nivel03_F-0002.pdf",
    );
    await expect(page.getByTestId("pdf-copy-path-btn")).toBeVisible();

    // 5. Na tabela "Ver folhas", salva PDF da folha e PDF do gabarito separado
    await page.getByTestId("close-preview-btn").click();
    await expect(page.getByTestId("worksheets-table")).toBeVisible();

    await page.getByTestId("save-answer-key-pdf-btn-F-0001").click();
    await expect(page.getByTestId("pdf-saved-banner")).toContainText(
      "Divisao_Nivel03_F-0001_Gabarito.pdf",
    );

    // 6. Corrige F-0001 (division.03) digitando quociente e resto separados
    // Primeiro consulta o gabarito na tela para preencher 19 certas e 1 errada
    await page.getByTestId("answer-key-btn-F-0001").click();
    await expect(page.getByTestId("answer-key-doc")).toBeVisible();
    const expectedAnswers: string[] = [];
    for (let pos = 1; pos <= 20; pos += 1) {
      const txt =
        (await page
          .locator(`[data-testid="answer-key-doc"]`)
          .locator(`text=/^${pos}\\./`)
          .first()
          .locator("..")
          .textContent()) ?? "";
      const match = txt.match(/(\d+)\s*r\s*(\d+)/i);
      expect(match, `gabarito da questão ${pos}: ${txt}`).not.toBeNull();
      expectedAnswers.push(`${match![1]} r ${match![2]}`);
    }
    await page.getByTestId("close-preview-btn").click();

    await page.getByTestId("grade-btn-F-0001").click();
    await expect(page.getByTestId("worksheet-grade-form")).toBeVisible();
    await expect(page.getByTestId("grade-time-section")).toBeVisible();
    await expect(
      page.getByTestId("grade-time-requirement-badge"),
    ).toContainText("Obrigatório");
    await expect(page.getByTestId("grade-submit-btn")).toBeDisabled();

    // Preenche tempo no topo (2 min 30 s)
    await page.getByTestId("grade-time-minutes").fill("2");
    await page.getByTestId("grade-time-seconds").fill("30");
    await expect(page.getByTestId("grade-submit-btn")).toBeEnabled();

    // Preenche as 20 questões de division.03 usando campos separados [quociente] r [resto]
    // Q1..Q19 certas (Q1 usando tecla 'r' para saltar ao resto); Q20 propositalmente errada
    for (let pos = 1; pos <= 20; pos += 1) {
      const [qStr, rStr] = expectedAnswers[pos - 1].split(" r ");
      const qInput = page.getByTestId(`grade-ans-q-${pos}`);
      const rInput = page.getByTestId(`grade-ans-r-${pos}`);
      await expect(qInput).toHaveAttribute("aria-label", "Quociente");
      await expect(rInput).toHaveAttribute("aria-label", "Resto");
      if (pos === 1) {
        await qInput.click();
        await qInput.type(qStr);
        await page.keyboard.press("r");
        await expect(rInput).toBeFocused();
        await rInput.type(rStr);
      } else if (pos === 20) {
        await qInput.fill("99");
        await rInput.fill("1");
      } else {
        await qInput.fill(qStr);
        await rInput.fill(rStr);
      }
    }

    await page.getByTestId("grade-submit-btn").click();
    await page.getByTestId("confirm-grade-submit-btn").click();
    await expect(page.getByTestId("grade-practice-result-view")).toBeVisible();
    await expect(page.getByTestId("grade-result-accuracy")).toContainText(
      "95%",
    );

    // 7. Gera folha de nivelamento de Soma, salva PDF e corrige com tempo opcional (7 min 15 s)
    await page.locator('header a[href="/"]').click();
    await page.getByTestId("placement-paper-addition").click();
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await page.getByTestId("save-pdf-preview-btn").click();
    await expect(page.getByTestId("pdf-saved-banner")).toContainText(
      "Nivelamento_Soma_F-0003.pdf",
    );

    await page.getByTestId("close-preview-btn").click();
    await page.getByTestId("grade-btn-F-0003").click();
    await expect(
      page.getByTestId("grade-time-requirement-badge"),
    ).toContainText("Opcional");
    await page.getByTestId("grade-time-minutes").fill("7");
    await page.getByTestId("grade-time-seconds").fill("15");

    await page.getByTestId("grade-mode-marks").click();
    for (let pos = 1; pos <= 4; pos += 1) {
      await page.getByTestId(`grade-mark-ok-${pos}`).click();
    }
    await page.getByTestId("grade-mark-err-5").click();
    await page.getByTestId("grade-stop-here-5").click();

    await page.getByTestId("grade-submit-btn").click();
    await page.getByTestId("confirm-grade-submit-btn").click();
    await expect(page.getByTestId("grade-placement-result-view")).toBeVisible();
    await page.getByTestId("grade-placement-details-btn").click();
    await expect(page.getByTestId("placement-result-duration")).toContainText(
      "7 min 15 s",
    );

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});
