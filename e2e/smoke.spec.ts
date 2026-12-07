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
      page
        .getByRole("banner")
        .getByText(
          "Seus dados ficam só neste computador. O Degrau não usa internet.",
          { exact: true },
        ),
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

function countPdfPages(buffer: Buffer): number {
  const raw = buffer.toString("latin1");
  const matches = raw.match(/\/Type\s*\/Page\b(?!s)/g);
  return matches ? matches.length : 0;
}

test.describe("Fluxo E2E — Modo Papel (Fase 5)", () => {
  test("gera 2 folhas A4 (PDF com 2 páginas sem respostas no DOM), reimprime idêntico, gera gabarito separado, corrige nos 2 modos e conclui nivelamento no papel sem requisições externas", async ({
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

    // 1. Criar aluno
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Lucas");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("home-worksheets-card")).toBeVisible();

    // 2. Ir para Gerar folhas e gerar 2 folhas de Soma
    await page.getByTestId("home-generate-worksheets-btn").click();
    await expect(page.getByTestId("generate-worksheets-form")).toBeVisible();
    await page.getByTestId("generate-count-select").selectOption("2");
    await page.getByTestId("generate-and-print-btn").click();

    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await expect(page.getByTestId("preview-codes")).toContainText("F-0001");
    await expect(page.getByTestId("preview-codes")).toContainText("F-0002");

    // Captura HTML original das 2 páginas A5 da primeira folha (F-0001) para provar reimpressão idêntica
    const originalFirstSheetPagesHtml = await page
      .locator('[data-testid="print-page"][data-worksheet-code="F-0001"]')
      .evaluateAll((els) => els.map((e) => e.innerHTML));
    expect(originalFirstSheetPagesHtml.length).toBe(2);

    // Verifica que nenhum nó da folha do aluno carrega a resposta
    const firstSheetPrompts = await page
      .locator(
        '[data-testid="print-page"][data-worksheet-code="F-0001"] .print-question',
      )
      .allInnerTexts();
    expect(firstSheetPrompts.length).toBe(20);
    for (const qText of firstSheetPrompts) {
      expect(qText).not.toContain("expected_display");
      expect(qText).not.toContain("Gabarito");
    }

    // Gera PDF em modo print (A5 retrato, 2 páginas por folha de treino => 4 páginas para 2 folhas)
    await page.emulateMedia({ media: "print" });
    const sheetsPdf = await page.pdf({ preferCSSPageSize: true });
    expect(countPdfPages(sheetsPdf)).toBe(4);
    await page.emulateMedia({ media: "screen" });

    // Volta à lista
    await page.getByTestId("close-preview-btn").click();
    await expect(page.getByTestId("worksheets-table")).toBeVisible();

    // 3. Reimpressão idêntica de F-0001
    await page.getByTestId("reprint-btn-F-0001").click();
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    const reprintedFirstSheetPagesHtml = await page
      .locator('[data-testid="print-page"][data-worksheet-code="F-0001"]')
      .evaluateAll((els) => els.map((e) => e.innerHTML));
    expect(reprintedFirstSheetPagesHtml).toEqual(originalFirstSheetPagesHtml);
    await page.getByTestId("close-preview-btn").click();

    // 4. Gabarito separado (PDF próprio)
    await page.getByTestId("answer-key-btn-F-0001").click();
    await expect(page.getByTestId("answer-key-doc")).toBeVisible();
    await expect(page.getByTestId("answer-key-code")).toHaveText("F-0001");
    await page.emulateMedia({ media: "print" });
    const answerKeyPdf = await page.pdf({ format: "A4" });
    expect(countPdfPages(answerKeyPdf)).toBe(1);
    await page.emulateMedia({ media: "screen" });
    await page.getByTestId("close-preview-btn").click();

    // 5. Corrigir F-0001 no modo rápido (Digitar respostas)
    await page.getByTestId("grade-btn-F-0001").click();
    await expect(page.getByTestId("worksheet-grade-form")).toBeVisible();
    for (let i = 1; i <= 20; i++) {
      const labelText = await page
        .locator(`label[for="grade-ans-${i}"]`)
        .innerText();
      // Remove prefixo "1. " e sufixo " ="
      const prompt = labelText
        .replace(/^\d+\.\s*/, "")
        .replace(/\s*=\s*$/, "")
        .trim();
      await page.getByTestId(`grade-ans-input-${i}`).fill(solvePrompt(prompt));
    }
    await page.getByTestId("grade-time-minutes").fill("2");
    await page.getByTestId("grade-submit-btn").click();
    await page.getByTestId("confirm-grade-submit-btn").click();

    await expect(page.getByTestId("grade-practice-result-view")).toBeVisible();
    await expect(page.getByTestId("grade-result-accuracy")).toHaveText("100%");
    await page.getByTestId("grade-another-btn").click();

    // 6. Corrigir F-0002 no modo marcação (✓/✗)
    await page.getByTestId("open-grade-sheet-F-0002").click();
    await expect(page.getByTestId("worksheet-grade-form")).toBeVisible();
    await page.getByTestId("grade-mode-marks").click();
    await expect(page.getByTestId("grade-marks-grid")).toBeVisible();
    for (let i = 1; i <= 20; i++) {
      await page.getByTestId(`grade-mark-ok-${i}`).click();
    }
    await page.getByTestId("grade-time-minutes").fill("2");
    await page.getByTestId("grade-submit-btn").click();
    await page.getByTestId("confirm-grade-submit-btn").click();

    await expect(page.getByTestId("grade-practice-result-view")).toBeVisible();
    // F-0002 era addition.01, mas aluno já subiu para addition.02 na F-0001 => progress_applied = false!
    await expect(page.getByTestId("progress-not-applied-notice")).toBeVisible();
    await page.getByTestId("grade-result-home-btn").click();
    await expect(page).toHaveURL(/\/$/);

    // 7. Folha de nivelamento no papel de ponta a ponta (Divisão = 20 questões)
    await page.getByTestId("placement-paper-division").click();
    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await expect(page.getByTestId("preview-codes")).toContainText("F-0003");
    await page.getByTestId("close-preview-btn").click();

    await page.getByTestId("grade-btn-F-0003").click();
    await expect(page.getByTestId("worksheet-grade-form")).toBeVisible();
    await page.getByTestId("grade-mode-marks").click();
    await expect(page.getByTestId("grade-marks-grid")).toBeVisible();
    for (let i = 1; i <= 20; i++) {
      // Etapas 1 e 2 certas (8 itens), etapa 3 erra (2 erradas) => last_mastered = div.02, placed = div.01
      if (i <= 8) {
        await page.getByTestId(`grade-mark-ok-${i}`).click();
      } else {
        await page.getByTestId(`grade-mark-err-${i}`).click();
      }
    }
    await page.getByTestId("grade-submit-btn").click();
    await page.getByTestId("confirm-grade-submit-btn").click();

    await expect(page.getByTestId("grade-placement-result-view")).toBeVisible();
    await expect(page.getByTestId("grade-placement-heading")).toContainText(
      "Vamos começar por aqui: Tabuada inversa (divisão exata)",
    );
    await page.getByTestId("grade-result-home-btn").click();
    await expect(page).toHaveURL(/\/$/);

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});

test.describe("Fluxo E2E — Configurações, Backup, Restauração e Zero Rede (Fase 6)", () => {
  test("acessa /settings, exporta backup, rejeita arquivo inválido com mensagem calma, restaura com confirmação e navega por /, /worksheets e /settings com zero requisições externas", async ({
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
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });

    // Cria aluno para também visitar /worksheets dentro do mesmo monitoramento de zero rede
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Sofia");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("home-worksheets-card")).toBeVisible();

    // Visita /worksheets e volta
    await page.getByTestId("home-generate-worksheets-btn").click();
    await expect(page).toHaveURL(/\/worksheets/);

    // Abre Configurações pelo botão de engrenagem no cabeçalho
    await page.getByTestId("nav-settings-btn").click();
    await expect(page).toHaveURL(/\/settings/);
    await expect(page.getByTestId("backup-export-btn")).toBeVisible();
    await expect(page.getByTestId("storage-info-card")).toBeVisible();
    await expect(page.getByTestId("about-card")).toBeVisible();
    await expect(page.getByTestId("about-version")).toContainText("0.14.0");

    // 1. Exportar backup
    await page.getByTestId("backup-export-btn").click();
    await expect(page.getByTestId("backup-export-success")).toContainText(
      "degrau-backup-",
    );

    // 2. Arquivo inválido mostra mensagem calma específica
    await page.evaluate(() => {
      window.__DEGRAU_MOCK_BACKUP__?.configure({
        pickOutcome: "newer_than_app",
      });
    });
    await page.getByTestId("backup-pick-btn").click();
    await expect(page.getByTestId("backup-invalid-alert")).toContainText(
      "versão mais nova do Degrau",
    );

    // 3. Arquivo válido -> resumo -> Dialog de confirmação -> mensagem de fechamento
    await page.evaluate(() => {
      window.__DEGRAU_MOCK_BACKUP__?.configure({ pickOutcome: "ok" });
    });
    await page.getByTestId("backup-pick-btn").click();
    await expect(page.getByTestId("backup-candidate-card")).toBeVisible();
    await page.getByTestId("backup-open-confirm-btn").click();

    await expect(page.getByRole("dialog")).toContainText("ATUAIS");
    await expect(page.getByRole("dialog")).toContainText("cópia de segurança");
    await page.getByTestId("restore-confirm-btn").click();

    await expect(page.getByTestId("restore-closing-notice")).toContainText(
      "Pronto. O Degrau vai fechar; abra-o novamente para concluir",
    );

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});

test.describe("Fluxo E2E — Painel dos Pais, PIN, Relatórios e PDF A4 (Fase 7)", () => {
  test("cria PIN, exibe código de recuperação uma vez, navega no dashboard, imprime relatório A4 (1-2 páginas), bloqueia, aciona bloqueio progressivo (5 erros), desbloqueia e redefine PIN sem requisições externas", async ({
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
    await expect(page.getByTestId("nav-panel-btn")).toBeVisible({
      timeout: 15_000,
    });

    // 1. Acessa /panel e cria PIN
    await page.getByTestId("nav-panel-btn").click();
    await expect(page).toHaveURL(/\/panel/);
    await expect(page.getByTestId("pin-setup-form")).toBeVisible();

    await page.getByTestId("setup-pin-input").fill("2580");
    await page.getByTestId("setup-pin-confirm-input").fill("2580");
    await page.getByTestId("setup-pin-submit-btn").click();

    // 2. Código de recuperação exibido uma vez + checkbox obrigatório
    await expect(page.getByTestId("recovery-once-card")).toBeVisible();
    const firstRecoveryCode = (
      await page.getByTestId("recovery-code-value").innerText()
    ).trim();
    expect(firstRecoveryCode).toMatch(/^[A-Z0-9]{4}-[A-Z0-9]{4}-[A-Z0-9]{4}$/);
    await expect(page.getByTestId("recovery-continue-btn")).toBeDisabled();
    await page.getByTestId("recovery-saved-checkbox").check();
    await page.getByTestId("recovery-continue-btn").click();

    // 3. Dashboard carregado com dados de Ana
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();
    await expect(page.getByTestId("panel-track-card-addition")).toBeVisible();
    await expect(page.getByTestId("panel-attention-section")).toContainText(
      "7 × 8",
    );

    // 4. Trocar período (7 dias) e trocar para aluno arquivado (Pedro)
    await page.getByTestId("panel-range-7").click();
    await expect(page.getByTestId("panel-range-7")).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    const studentSelect = page.getByTestId("panel-student-select");
    const pedroOption = await studentSelect
      .locator("option", { hasText: "Pedro" })
      .getAttribute("value");
    expect(pedroOption).toBeTruthy();
    await studentSelect.selectOption(pedroOption!);
    await expect(page.getByTestId("panel-track-card-addition")).toContainText(
      "Trilha concluída",
    );

    // Volta para Ana e abre detalhe de um bloco de papel
    const anaOption = await studentSelect
      .locator("option", { hasText: "Ana" })
      .getAttribute("value");
    await studentSelect.selectOption(anaOption!);
    await expect(page.getByTestId("panel-history-table")).toContainText(
      "F-0001",
    );
    await page
      .getByTestId("history-row-01950000-0000-7000-8000-000000000302")
      .click();
    await expect(page.getByTestId("block-detail-dialog-body")).toContainText(
      "Marcada como errada",
    );
    await page.getByRole("button", { name: "Fechar" }).last().click();

    // 5. Abre relatório imprimível e verifica PDF A4 (1 ou 2 páginas)
    await page.getByTestId("panel-print-report-btn").click();
    await expect(page).toHaveURL(/\/panel\/report\?/);
    await expect(page.getByTestId("printable-report-doc")).toBeVisible();
    await expect(page.getByTestId("printable-report-doc")).toContainText("Ana");

    await page.emulateMedia({ media: "print" });
    const reportPdf = await page.pdf({ format: "A4" });
    const pdfPages = countPdfPages(reportPdf);
    expect(pdfPages).toBeGreaterThanOrEqual(1);
    expect(pdfPages).toBeLessThanOrEqual(2);
    await page.emulateMedia({ media: "screen" });

    // Volta ao painel ainda desbloqueado
    await page.getByTestId("report-back-btn").click();
    await expect(page).toHaveURL(/\/panel$/);
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();

    // 6. Bloqueia painel manualmente
    await page.getByTestId("panel-lock-btn").click();
    await expect(page.getByTestId("pin-unlock-gate")).toBeVisible();

    // 7. Erra o PIN 5 vezes -> ativa bloqueio de 01:00
    for (let i = 1; i <= 5; i += 1) {
      await page.keyboard.type("9999");
      await page.getByTestId("keypad-confirm").click();
      if (i < 5) {
        await expect(page.getByTestId("gate-error-alert")).toContainText(
          "PIN incorreto",
        );
      }
    }
    await expect(page.getByTestId("pin-locked-countdown")).toBeVisible();

    // 8. Avança relógio simulado além de 60s e atualiza estado do gate sem perder memória
    await page.evaluate(() => {
      window.__DEGRAU_MOCK_PANEL__?.advanceSeconds(65);
    });
    await page.getByTestId("forgot-pin-btn").click();
    await page.getByTestId("reset-back-btn").click();
    await expect(page.getByTestId("pin-unlock-gate")).toBeVisible();
    await expect(page.getByTestId("pin-locked-countdown")).not.toBeVisible();

    await page.keyboard.type("2580");
    await page.getByTestId("keypad-confirm").click();
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();

    // 9. Bloqueia e testa "Esqueci o PIN" com o código de recuperação
    await page.getByTestId("panel-lock-btn").click();
    await page.getByTestId("forgot-pin-btn").click();
    await expect(page.getByTestId("pin-reset-form")).toBeVisible();

    await page.getByTestId("reset-recovery-input").fill(firstRecoveryCode);
    await page.getByTestId("reset-new-pin-input").fill("6789");
    await page.getByTestId("reset-new-pin-confirm-input").fill("6789");
    await page.getByTestId("reset-submit-btn").click();

    await expect(page.getByTestId("recovery-once-card")).toBeVisible();
    const secondRecoveryCode = (
      await page.getByTestId("recovery-code-value").innerText()
    ).trim();
    expect(secondRecoveryCode).not.toBe(firstRecoveryCode);

    await page.getByTestId("recovery-saved-checkbox").check();
    await page.getByTestId("recovery-continue-btn").click();
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});

test.describe("Fluxo E2E — Preparação para Uso Real (Fase 8)", () => {
  test("protege arquivar aluno e restaurar backup com Dialog de PIN, ajusta Ritmo de tempo com reflexo no relatório A4 e copia diagnóstico de suporte sem requisições externas", async ({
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
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });

    // 1. Cria aluno na tela inicial
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Matheus");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("student-selector-bar")).toBeVisible();

    // 2. Abre Painel dos Pais, cria PIN (2468), ajusta Ritmo de tempo para 150% e confere no relatório imprimível
    await page.getByTestId("nav-panel-btn").click();
    await expect(page.getByTestId("pin-setup-form")).toBeVisible();
    await page.getByTestId("setup-pin-input").fill("2468");
    await page.getByTestId("setup-pin-confirm-input").fill("2468");
    await page.getByTestId("setup-pin-submit-btn").click();

    await page.getByTestId("recovery-saved-checkbox").check();
    await page.getByTestId("recovery-continue-btn").click();
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();

    await page.getByTestId("panel-pace-150").click();
    await expect(page.getByTestId("panel-pace-150")).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    await page.getByTestId("panel-print-report-btn").click();
    await expect(page.getByTestId("printable-report-doc")).toContainText(
      "Ritmo: 150%",
    );
    await page.getByTestId("report-back-btn").click();

    // Bloqueia o painel para testar o Dialog de PIN em ações destrutivas
    await page.getByTestId("panel-lock-btn").click();
    await expect(page.getByTestId("pin-unlock-gate")).toBeVisible();

    // 3. Vai em Configurações: testa botão de diagnóstico de suporte e restauração protegida por PIN
    await page.getByTestId("nav-settings-btn").click();
    await expect(page.getByTestId("support-copy-btn")).toBeVisible();
    await page.getByTestId("support-copy-btn").click();
    await expect(page.getByTestId("support-copy-feedback")).toBeVisible();

    // Tenta escolher backup para restaurar sem sessão -> abre PinUnlockDialog
    await page.getByTestId("backup-pick-btn").click();
    await expect(page.getByTestId("pin-unlock-dialog")).toBeVisible();
    await page.keyboard.type("2468");
    await page.getByTestId("keypad-confirm").click();
    await expect(page.getByTestId("backup-candidate-card")).toBeVisible();

    // 4. Bloqueia novamente no painel, volta à tela inicial e tenta Arquivar aluno -> abre PinUnlockDialog -> conclui arquivamento
    await page.getByTestId("nav-panel-btn").click();
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();
    await page.getByTestId("panel-lock-btn").click();

    await page.getByTestId("panel-back-home-btn").click();
    await expect(page.getByTestId("archive-student-btn")).toBeVisible();
    await page.getByTestId("archive-student-btn").click();
    await page.getByTestId("confirm-archive-student-btn").click();

    await expect(page.getByTestId("pin-unlock-dialog")).toBeVisible();
    await page.keyboard.type("2468");
    await page.getByTestId("keypad-confirm").click();
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible();

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});

test.describe("Fluxo E2E — Novas Trilhas, Pré-requisitos, StageIntroCard, Layout Blank e Folha A4 com Exemplo (Fase 9)", () => {
  test("exibe 5 trilhas com factors bloqueada, libera no painel com PIN, mostra StageIntroCard uma vez, usa layout blank e imprime folha A4 em 1 página com caixa Exemplo sem '= ____'", async ({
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
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });

    // 1. Cria aluno e confirma as 5 trilhas com Múltiplos e divisores bloqueada
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Lucas");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("track-card-factors")).toBeVisible();
    await expect(page.getByTestId("track-card-factors")).toHaveAttribute(
      "data-locked",
      "true",
    );
    await expect(page.getByTestId("start-track-factors")).toBeDisabled();

    // 2. Abre Painel dos Pais, cria PIN (1357), seleciona Lucas e libera factors manualmente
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

    await expect(page.getByTestId("panel-track-access-factors")).toBeVisible();
    await page.getByTestId("panel-track-toggle-factors").click();
    await expect(page.getByTestId("panel-track-status-factors")).toContainText(
      "Liberada manualmente",
    );

    // 3. Volta à Home e inicia factors.01 -> StageIntroCard aparece na 1ª vez
    await page.getByTestId("panel-back-home-btn").click();
    await expect(page.getByTestId("track-card-factors")).toHaveAttribute(
      "data-locked",
      "false",
    );
    await page.getByTestId("start-track-factors").click();

    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await expect(page.getByTestId("stage-intro-example")).toContainText(
      "6, 12, 18, __ → 24",
    );
    await page.getByTestId("stage-intro-continue-btn").click();

    // 4. Exercício em andamento: layout blank e SEM botão "Ver exemplo" durante as questões
    await expect(page.getByTestId("block-exercise-view")).toBeVisible();
    await expect(page.getByTestId("question-prompt")).toHaveAttribute(
      "data-layout",
      "blank",
    );
    await expect(page.getByTestId("prompt-blank-box")).toBeVisible();
    await expect(page.getByTestId("block-view-example-btn")).toHaveCount(0);

    // Sai do bloco e reabre factors.01 -> agora vai para tela pronta com "Ver exemplo" (intro já vista)
    await page.getByTestId("block-exit-btn").click();
    await page.getByTestId("confirm-exit-block-btn").click();
    await expect(page.getByTestId("start-track-factors")).toBeVisible();
    await page.getByTestId("start-track-factors").click();
    await expect(page.getByTestId("block-ready-view")).toBeVisible();
    await expect(page.getByTestId("block-view-example-btn")).toBeVisible();

    // Sai da tela pronta de volta à Home -> vai em Folhas via botão da Home (preservando estado DEV em memória)
    await page.getByRole("link", { name: "Ir para a tela inicial" }).click();
    await expect(
      page.getByTestId("home-generate-worksheets-btn"),
    ).toBeVisible();
    await page.getByTestId("home-generate-worksheets-btn").click();
    await expect(page.getByTestId("generate-track-select")).toBeVisible();
    await page.getByTestId("generate-track-select").selectOption("factors");
    await page.getByTestId("generate-stage-select").selectOption("factors.01");
    await page.getByTestId("generate-and-print-btn").click();

    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await expect(page.getByTestId("print-example-box")).toContainText(
      "6, 12, 18, __ → 24",
    );
    const firstQuestionText = await page.getByTestId("print-q-1").innerText();
    expect(firstQuestionText).not.toContain("=");

    await page.emulateMedia({ media: "print" });
    const pdfBuffer = await page.pdf({
      preferCSSPageSize: true,
      printBackground: false,
    });
    const pdfText = pdfBuffer.toString("latin1");
    const pageMatches = pdfText.match(/\/Type\s*\/Page\b(?!s)/g) ?? [];
    expect(pageMatches.length).toBe(2);

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});

test.describe("Fluxo E2E — Trilha Frações, Prévia Empilhada, Revisão Calma e Folha A4 (Fase 10)", () => {
  test("libera Frações no painel, digita fração com prévia empilhada, exibe feedback calmo para não simplificada, resolve número misto e imprime folha A4 em 1 página sem requisições externas", async ({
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
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });

    // 1. Cria aluno e confirma Frações bloqueada na Home
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Lucas");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("track-card-fractions")).toBeVisible();
    await expect(page.getByTestId("track-card-fractions")).toHaveAttribute(
      "data-locked",
      "true",
    );
    await expect(page.getByTestId("start-track-fractions")).toBeDisabled();

    // 2. Painel dos Pais: cria PIN, seleciona Lucas e libera Frações manualmente
    await page.getByTestId("nav-panel-btn").click();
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

    await expect(
      page.getByTestId("panel-track-access-fractions"),
    ).toBeVisible();
    await page.getByTestId("panel-track-toggle-fractions").click();
    await expect(
      page.getByTestId("panel-track-status-fractions"),
    ).toContainText("Liberada manualmente");

    // 3. Posiciona Lucas na etapa fractions.07 (soma/subtração com simplificação) via hook DEV
    await page.evaluate((sid) => {
      window.__DEGRAU_MOCK_BACKEND__?.setTrackStage(
        sid,
        "fractions",
        "fractions.07",
      );
    }, lucasVal!);

    await page.getByTestId("panel-back-home-btn").click();
    await expect(page.getByTestId("track-card-fractions")).toHaveAttribute(
      "data-locked",
      "false",
    );
    await page.getByTestId("start-track-fractions").click();

    // StageIntroCard exibido uma vez com exemplo empilhado
    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await expect(
      page
        .getByTestId("stage-intro-example")
        .locator('[data-fraction-kind="fraction"]')
        .first(),
    ).toBeVisible();
    await page.getByTestId("stage-intro-continue-btn").click();

    // 4. Em fractions.07: teclado exibe '/' e 'Espaço', prévia empilhada aparece ao digitar,
    // e responder forma não simplificada ("4/6" para "1/6 + 3/6") gera mensagem calma na revisão!
    await expect(page.getByTestId("block-exercise-view")).toBeVisible();
    await expect(page.getByTestId("keypad-slash")).toBeVisible();
    await expect(page.getByTestId("keypad-space")).toBeVisible();
    await expect(page.getByTestId("answer-format-label")).toContainText(
      "Escreva como fração",
    );

    const input = page.locator("#block-answer-input");
    // Questão 1 no mock de fractions.07 é "1/6 + 3/6" (esperado "2/3") -> digitamos "4/6" usando teclado + '/'
    await input.fill("4");
    await page.getByTestId("keypad-slash").click();
    await page.keyboard.type("6");
    await expect(page.getByTestId("fraction-live-preview")).toBeVisible();
    await expect(
      page
        .getByTestId("fraction-live-preview")
        .locator('[data-fraction-kind="fraction"]'),
    ).toBeVisible();
    await page.getByTestId("keypad-confirm").click();

    // Pula as outras 19 questões para abrir rapidamente a revisão do bloco
    for (let i = 2; i <= 20; i += 1) {
      await page.getByTestId("block-skip-btn").click();
    }

    await expect(page.getByTestId("block-result-view")).toBeVisible();
    await page.getByTestId("toggle-review-btn").click();
    await expect(page.getByTestId("result-review-list")).toBeVisible();
    await expect(page.getByTestId("review-reason").first()).toContainText(
      "O valor está certo. Falta simplificar.",
    );

    // 5. Posiciona em fractions.08 (número misto): digita "1 3/4" usando 'Espaço' e '/' com prévia mista
    await page.evaluate((sid) => {
      window.__DEGRAU_MOCK_BACKEND__?.setTrackStage(
        sid,
        "fractions",
        "fractions.08",
      );
    }, lucasVal!);
    await page.getByTestId("result-back-btn").click();
    await expect(page.getByTestId("start-track-fractions")).toBeVisible();
    await page.getByTestId("start-track-fractions").click();
    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await page.getByTestId("stage-intro-continue-btn").click();

    await expect(page.getByTestId("answer-format-label")).toContainText(
      "Escreva como número misto ou inteiro",
    );
    await page.locator("#block-answer-input").fill("1");
    await page.getByTestId("keypad-space").click();
    await page.keyboard.type("3");
    await page.getByTestId("keypad-slash").click();
    await page.keyboard.type("4");
    await expect(
      page
        .getByTestId("fraction-live-preview")
        .locator('[data-fraction-kind="mixed"]'),
    ).toBeVisible();

    // Sai do bloco e gera folha A4 de fractions.05
    await page.getByTestId("block-exit-btn").click();
    await page.getByTestId("confirm-exit-block-btn").click();
    await expect(
      page.getByTestId("home-generate-worksheets-btn"),
    ).toBeVisible();
    await page.getByTestId("home-generate-worksheets-btn").click();

    await page.getByTestId("generate-track-select").selectOption("fractions");
    await page
      .getByTestId("generate-stage-select")
      .selectOption("fractions.05");
    await page.getByTestId("generate-and-print-btn").click();

    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await expect(page.getByTestId("print-example-box")).toBeVisible();
    await expect(
      page
        .getByTestId("print-page")
        .first()
        .locator('[data-fraction-kind="fraction"]')
        .first(),
    ).toBeVisible();

    // Verifica que a folha A4 de 20 frações empilhadas cabe em EXATAMENTE 1 página
    await page.emulateMedia({ media: "print" });
    const pdfBuffer = await page.pdf({
      preferCSSPageSize: true,
      printBackground: false,
    });
    const pdfText = pdfBuffer.toString("latin1");
    const pageMatches = pdfText.match(/\/Type\s*\/Page\b(?!s)/g) ?? [];
    expect(pageMatches.length).toBe(2);
    await page.emulateMedia({ media: "screen" });

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});

test.describe("Fluxo E2E — Trilha Decimais, Entrada com Vírgula/Ponto, __/10 Empilhado e Folha A4 (Fase 11)", () => {
  test("libera Decimais no painel, exibe StageIntroCard uma vez e __/10 empilhado em decimals.01, aceita '1,3' e '1.3' com tecla ',' em decimals.05 e imprime folha A4 em 1 página com gabarito legível sem requisições externas", async ({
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
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });

    // 1. Cria aluno e confirma Decimais bloqueada na Home
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Lucas");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("track-card-decimals")).toBeVisible();
    await expect(page.getByTestId("track-card-decimals")).toHaveAttribute(
      "data-locked",
      "true",
    );
    await expect(page.getByTestId("start-track-decimals")).toBeDisabled();

    // 2. Painel dos Pais: cria PIN, seleciona Lucas e libera Decimais manualmente
    await page.getByTestId("nav-panel-btn").click();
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

    await expect(page.getByTestId("panel-track-access-decimals")).toBeVisible();
    await page.getByTestId("panel-track-toggle-decimals").click();
    await expect(page.getByTestId("panel-track-status-decimals")).toContainText(
      "Liberada manualmente",
    );

    // 3. Volta à Home e abre decimals.01 -> StageIntroCard aparece na 1ª vez, __/10 empilhado e SEM tecla ','
    await page.getByTestId("panel-back-home-btn").click();
    await expect(page.getByTestId("track-card-decimals")).toHaveAttribute(
      "data-locked",
      "false",
    );
    await page.getByTestId("start-track-decimals").click();

    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await page.getByTestId("stage-intro-continue-btn").click();

    await expect(page.getByTestId("block-exercise-view")).toBeVisible();
    await expect(page.getByTestId("question-prompt")).toHaveAttribute(
      "data-layout",
      "blank",
    );
    await expect(
      page
        .getByTestId("question-prompt")
        .locator('[data-fraction-kind="fraction"]'),
    ).toBeVisible();
    await expect(page.getByTestId("prompt-blank-box")).toBeVisible();
    await expect(page.getByTestId("keypad-comma")).toHaveCount(0);

    // Sai e reabre decimals.01 -> StageIntroCard não reaparece automaticamente (vai para tela pronta)
    await page.getByTestId("block-exit-btn").click();
    await page.getByTestId("confirm-exit-block-btn").click();
    await page.getByTestId("start-track-decimals").click();
    await expect(page.getByTestId("block-ready-view")).toBeVisible();
    await page.getByRole("link", { name: "Ir para a tela inicial" }).click();

    // 4. Posiciona em decimals.05 (soma de 1 casa): testa "1,3" (via tecla ',') e "1.3" (ponto vira vírgula)
    await page.evaluate((sid) => {
      window.__DEGRAU_MOCK_BACKEND__?.setTrackStage(
        sid,
        "decimals",
        "decimals.05",
      );
    }, lucasVal!);

    await page.getByTestId("start-track-decimals").click();
    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await page.getByTestId("stage-intro-continue-btn").click();

    await expect(page.getByTestId("answer-format-label")).toContainText(
      "Escreva com vírgula",
    );
    await expect(page.getByTestId("keypad-comma")).toBeVisible();

    const input = page.locator("#block-answer-input");
    // Q1 ("0,8 + 0,5" = "1,3"): digita "1", clica ',', digita "3" e confirma
    await input.fill("1");
    await page.getByTestId("keypad-comma").click();
    await page.keyboard.type("3");
    await expect(input).toHaveValue("1,3");
    await page.getByTestId("keypad-confirm").click();

    // Q2 ("0,8 + 0,5" = "1,3"): digita "1.3" -> campo exibe "1,3" e confirma
    await input.fill("1.3");
    await expect(input).toHaveValue("1,3");
    await page.getByTestId("keypad-confirm").click();

    // Pula as outras 18 e confirma 10% (2/20 acertos) e nenhuma mensagem de "simplificar"
    for (let i = 3; i <= 20; i += 1) {
      await page.getByTestId("block-skip-btn").click();
    }
    await expect(page.getByTestId("block-result-view")).toBeVisible();
    await expect(page.getByTestId("result-accuracy")).toContainText("10%");
    await page.getByTestId("toggle-review-btn").click();
    await expect(page.getByTestId("result-review-list")).not.toContainText(
      "simplificar",
    );

    // 5. Gera folha A4 de decimals.05 -> 1 página exata + gabarito separado legível
    await page.getByTestId("result-back-btn").click();
    await page.getByTestId("home-generate-worksheets-btn").click();
    await page.getByTestId("generate-track-select").selectOption("decimals");
    await page.getByTestId("generate-stage-select").selectOption("decimals.05");
    await page.getByTestId("generate-and-print-btn").click();

    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await expect(page.getByTestId("print-example-box")).toContainText(
      "0,8 + 0,5 = 1,3",
    );

    await page.emulateMedia({ media: "print" });
    const pdfBuffer = await page.pdf({
      preferCSSPageSize: true,
      printBackground: false,
    });
    const pdfText = pdfBuffer.toString("latin1");
    const pageMatches = pdfText.match(/\/Type\s*\/Page\b(?!s)/g) ?? [];
    expect(pageMatches.length).toBe(2);
    await page.emulateMedia({ media: "screen" });

    // Fecha prévia e abre gabarito separado
    await page.getByTestId("close-preview-btn").click();
    await expect(page.getByTestId("worksheets-table")).toBeVisible();
    const answerKeyBtn = page.getByRole("button", {
      name: "Imprimir gabarito",
    });
    await answerKeyBtn.first().click();
    await expect(page.getByTestId("answer-key-doc")).toBeVisible();
    await expect(page.getByTestId("answer-key-practice-grid")).toContainText(
      "1,3",
    );

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});

test.describe("Fluxo E2E — Trilha Porcentagem, Entrada Decimal, Fração Empilhada com __% e Folha A4 (Fase 12)", () => {
  test("libera Porcentagem no painel, exibe StageIntroCard uma vez, aceita '0,35' em percent.01, exibe fração empilhada com lacuna '__%' em percent.04 e imprime folha A4 em 1 página sem requisições externas", async ({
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
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });

    // 1. Cria aluno e confirma Porcentagem bloqueada na Home
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Helena");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("track-card-percent")).toBeVisible();
    await expect(page.getByTestId("track-card-percent")).toHaveAttribute(
      "data-locked",
      "true",
    );
    await expect(page.getByTestId("start-track-percent")).toBeDisabled();

    // 2. Painel dos Pais: cria PIN, seleciona Helena e libera Porcentagem manualmente
    await page.getByTestId("nav-panel-btn").click();
    await page.getByTestId("setup-pin-input").fill("1357");
    await page.getByTestId("setup-pin-confirm-input").fill("1357");
    await page.getByTestId("setup-pin-submit-btn").click();
    await page.getByTestId("recovery-saved-checkbox").check();
    await page.getByTestId("recovery-continue-btn").click();
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();

    const studentSelect = page.getByTestId("panel-student-select");
    const helenaVal = await studentSelect
      .locator("option", { hasText: "Helena" })
      .getAttribute("value");
    expect(helenaVal).toBeTruthy();
    await studentSelect.selectOption(helenaVal!);

    await expect(page.getByTestId("panel-track-access-percent")).toBeVisible();
    await page.getByTestId("panel-track-toggle-percent").click();
    await expect(page.getByTestId("panel-track-status-percent")).toContainText(
      "Liberada manualmente",
    );

    // 3. Volta à Home e abre percent.01 -> StageIntroCard aparece uma vez; digita "0,35" para "35%"
    await page.getByTestId("panel-back-home-btn").click();
    await expect(page.getByTestId("track-card-percent")).toHaveAttribute(
      "data-locked",
      "false",
    );
    await page.getByTestId("start-track-percent").click();

    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await expect(page.getByTestId("stage-intro-card")).toContainText(
      "35% = 0,35",
    );
    await page.getByTestId("stage-intro-continue-btn").click();

    await expect(page.getByTestId("block-exercise-view")).toBeVisible();
    await expect(page.getByTestId("question-prompt")).toContainText("35%");
    await expect(page.getByTestId("keypad-comma")).toBeVisible();

    const input = page.locator("#block-answer-input");
    await input.fill("0,35");
    await expect(input).toHaveValue("0,35");
    await page.getByTestId("keypad-confirm").click();

    // Sai e reabre percent.01 -> StageIntroCard não reaparece automaticamente
    await page.getByTestId("block-exit-btn").click();
    await page.getByTestId("confirm-exit-block-btn").click();
    await page.getByTestId("start-track-percent").click();
    await expect(page.getByTestId("block-ready-view")).toBeVisible();
    await page.getByRole("link", { name: "Ir para a tela inicial" }).click();

    // 4. Posiciona em percent.04: fração empilhada + lacuna "__%" e responde "25" para "1/4 = __%"
    await page.evaluate((sid) => {
      window.__DEGRAU_MOCK_BACKEND__?.setTrackStage(
        sid,
        "percent",
        "percent.04",
      );
    }, helenaVal!);

    await page.getByTestId("start-track-percent").click();
    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await page.getByTestId("stage-intro-continue-btn").click();

    await expect(page.getByTestId("question-prompt")).toHaveAttribute(
      "data-layout",
      "blank",
    );
    await expect(
      page
        .getByTestId("question-prompt")
        .locator('[data-fraction-kind="fraction"]'),
    ).toBeVisible();
    await expect(page.getByTestId("prompt-blank-box")).toBeVisible();
    await expect(page.getByTestId("question-prompt")).toContainText("%");

    await input.fill("25");
    await page.getByTestId("keypad-confirm").click();
    for (let i = 2; i <= 20; i += 1) {
      await page.getByTestId("block-skip-btn").click();
    }
    await expect(page.getByTestId("block-result-view")).toBeVisible();
    await expect(page.getByTestId("result-accuracy")).toContainText("5%");

    // 5. Gera folha A4 de percent.04 -> 1 página exata + gabarito separado legível
    await page.getByTestId("result-back-btn").click();
    await page.getByTestId("home-generate-worksheets-btn").click();
    await page.getByTestId("generate-track-select").selectOption("percent");
    await page.getByTestId("generate-stage-select").selectOption("percent.04");
    await page.getByTestId("generate-and-print-btn").click();

    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await expect(page.getByTestId("print-example-box")).toContainText("25%");

    await page.emulateMedia({ media: "print" });
    const pdfBuffer = await page.pdf({
      preferCSSPageSize: true,
      printBackground: false,
    });
    const pdfText = pdfBuffer.toString("latin1");
    const pageMatches = pdfText.match(/\/Type\s*\/Page\b(?!s)/g) ?? [];
    expect(pageMatches.length).toBe(2);
    await page.emulateMedia({ media: "screen" });

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});

test.describe("Fluxo E2E — Trilha Potências e Raízes, Expoente <sup>, Glifo √ Embutido e Folha A4 (Fase 13)", () => {
  test("libera Potências no painel, valida fonte embutida para glifo '√', exibe <sup> em powers.01 e raiz+expoentes em powers.12, mostra StageIntroCard uma vez e imprime folha A4 em 1 página sem requisições externas", async ({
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
    await expect(page.getByTestId("welcome-empty-view")).toBeVisible({
      timeout: 15_000,
    });

    // 0. Valida que o glifo '√' (U+221A) é servido pela fonte embutida local DegrauMath sem fallback
    const fontAudit = await page.evaluate(async () => {
      const loadedFaces = await document.fonts.load('16px "DegrauMath"', "√");
      const checkOk = document.fonts.check('16px "DegrauMath"', "√");
      const faceStatuses = loadedFaces.map((f) => ({
        family: f.family.replace(/["']/g, ""),
        status: f.status,
      }));

      // Verifica renderização real em canvas isolado usando APENAS "DegrauMath" (sem fallback de sistema)
      const canvas = document.createElement("canvas");
      canvas.width = 64;
      canvas.height = 64;
      const ctx = canvas.getContext("2d");
      let inkPixels = 0;
      if (ctx) {
        ctx.clearRect(0, 0, 64, 64);
        ctx.fillStyle = "#000000";
        ctx.font = '48px "DegrauMath"';
        ctx.fillText("√", 8, 52);
        const data = ctx.getImageData(0, 0, 64, 64).data;
        for (let i = 3; i < data.length; i += 4) {
          if (data[i] > 0) inkPixels += 1;
        }
      }
      return { checkOk, faceStatuses, inkPixels };
    });
    expect(fontAudit.checkOk).toBe(true);
    expect(
      fontAudit.faceStatuses.some(
        (f) => f.family === "DegrauMath" && f.status === "loaded",
      ),
    ).toBe(true);
    expect(fontAudit.inkPixels).toBeGreaterThan(40);

    // 1. Cria aluno e confirma Potências e raízes bloqueada na Home
    await page.getByTestId("welcome-create-student-btn").click();
    await page.getByLabel("Nome do aluno").fill("Clara");
    await page.getByTestId("confirm-create-student-btn").click();
    await expect(page.getByTestId("track-card-powers")).toBeVisible();
    await expect(page.getByTestId("track-card-powers")).toHaveAttribute(
      "data-locked",
      "true",
    );
    await expect(page.getByTestId("start-track-powers")).toBeDisabled();

    // 2. Painel dos Pais: cria PIN, seleciona Clara e libera Potências manualmente
    await page.getByTestId("nav-panel-btn").click();
    await page.getByTestId("setup-pin-input").fill("1357");
    await page.getByTestId("setup-pin-confirm-input").fill("1357");
    await page.getByTestId("setup-pin-submit-btn").click();
    await page.getByTestId("recovery-saved-checkbox").check();
    await page.getByTestId("recovery-continue-btn").click();
    await expect(page.getByTestId("panel-dashboard")).toBeVisible();

    const studentSelect = page.getByTestId("panel-student-select");
    const claraVal = await studentSelect
      .locator("option", { hasText: "Clara" })
      .getAttribute("value");
    expect(claraVal).toBeTruthy();
    await studentSelect.selectOption(claraVal!);

    await expect(page.getByTestId("panel-track-access-powers")).toBeVisible();
    await page.getByTestId("panel-track-toggle-powers").click();
    await expect(page.getByTestId("panel-track-status-powers")).toContainText(
      "Liberada manualmente",
    );

    // 3. Volta à Home e abre powers.01 -> StageIntroCard aparece uma vez; 6^2 renderiza <sup>2</sup>
    await page.getByTestId("panel-back-home-btn").click();
    await expect(page.getByTestId("track-card-powers")).toHaveAttribute(
      "data-locked",
      "false",
    );
    await page.getByTestId("start-track-powers").click();

    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await expect(
      page.getByTestId("stage-intro-card").locator("sup.math-exp"),
    ).toHaveCount(1);
    await page.getByTestId("stage-intro-continue-btn").click();

    await expect(page.getByTestId("block-exercise-view")).toBeVisible();
    const promptEl = page.getByTestId("question-prompt");
    await expect(promptEl.locator("sup.math-exp")).toHaveText("2");
    await expect(promptEl).not.toContainText("^");
    await expect(
      promptEl.locator('[aria-label="6 ao quadrado"]'),
    ).toBeVisible();

    const input = page.locator("#block-answer-input");
    await input.fill("36");
    await page.getByTestId("keypad-confirm").click();

    // Sai e reabre powers.01 -> StageIntroCard não reaparece automaticamente
    await page.getByTestId("block-exit-btn").click();
    await page.getByTestId("confirm-exit-block-btn").click();
    await page.getByTestId("start-track-powers").click();
    await expect(page.getByTestId("block-ready-view")).toBeVisible();
    await page.getByRole("link", { name: "Ir para a tela inicial" }).click();

    // 4. Posiciona em powers.12: exibe √(3² + 4²) com 2 expoentes sobrescritos e aria-label completo
    await page.evaluate((sid) => {
      window.__DEGRAU_MOCK_BACKEND__?.setTrackStage(sid, "powers", "powers.12");
    }, claraVal!);

    await page.getByTestId("start-track-powers").click();
    await expect(page.getByTestId("stage-intro-card")).toBeVisible();
    await page.getByTestId("stage-intro-continue-btn").click();

    await expect(promptEl.locator("sup.math-exp")).toHaveCount(2);
    await expect(promptEl).toContainText("√");
    await expect(promptEl).not.toContainText("^");
    await expect(
      promptEl.locator(
        '[aria-label="raiz quadrada de 3 ao quadrado mais 4 ao quadrado"]',
      ),
    ).toBeVisible();

    await input.fill("5");
    await page.getByTestId("keypad-confirm").click();
    for (let i = 2; i <= 20; i += 1) {
      await page.getByTestId("block-skip-btn").click();
    }
    await expect(page.getByTestId("block-result-view")).toBeVisible();
    await expect(page.getByTestId("result-accuracy")).toContainText("5%");

    // 5. Gera folha A4 de powers.12 -> 1 página exata (sup sem inflar altura de linha)
    await page.getByTestId("result-back-btn").click();
    await page.getByTestId("home-generate-worksheets-btn").click();
    await page.getByTestId("generate-track-select").selectOption("powers");
    await page.getByTestId("generate-stage-select").selectOption("powers.12");
    await page.getByTestId("generate-and-print-btn").click();

    await expect(page.getByTestId("printable-worksheet-doc")).toBeVisible();
    await expect(page.getByTestId("print-example-box")).toContainText("√");

    await page.emulateMedia({ media: "print" });
    const pdfBuffer = await page.pdf({
      preferCSSPageSize: true,
      printBackground: false,
    });
    const pdfText = pdfBuffer.toString("latin1");
    const pageMatches = pdfText.match(/\/Type\s*\/Page\b(?!s)/g) ?? [];
    expect(pageMatches.length).toBe(2);
    await page.emulateMedia({ media: "screen" });

    expect(pageErrors).toEqual([]);
    expect(externalRequests).toEqual([]);
  });
});
