# Relatório da Fase 16 — Folha de Lembretes (A4 Retrato P&B)

- **Branch:** `fase-16-lembretes` (criada a partir de `fase-15-contas-armadas` `e00690f`; PR com base `fase-15-contas-armadas`, pronto para rebase sobre `main` quando os PRs #17 e #18 forem mergeados)
- **Versão:** `0.14.0` (mantida sem bump, sem tag e sem instaladores)
- **Migrações / Dependências / Capabilities:** nenhuma migração nova (`schema_version = 4`), nenhuma dependência nova (Rust ou JS), nenhum novo comando Tauri, `capabilities/default.json = ["core:default"]`.
- **Banco real (`%APPDATA%\com.degrau.desktop`):** intocado em todo o ciclo.

---

## 1. Resumo das Alterações

1. **Documento separado em A4 retrato P&B (`RemindersDoc.svelte`, `src/lib/print/reminders.ts`, `src/app.css`):**
   - Página nomeada `@page reminders { size: A4 portrait; margin: 0; }` com padding interno de `15 mm` em `.print-page-reminders`.
   - Exibe o título `"Degrau — Folha de lembretes"`, o nome da trilha, nota calma (`"Guia de apoio com um exemplo de cada etapa. Não traz respostas das folhas."`) e contador `"página p/N"`.
   - Lista o nome (`stage.<track>.<nn>`) e o exemplo (`stage.<track>.<nn>.example`) de cada etapa via i18n, renderizando frações empilhadas, caixas de lacuna, expoentes sobrescritos (`<sup>`) e raiz quadrada (`√` / `DegrauMath`) pelo componente `FractionText`.
   - Paginação equilibrada (`planReminderPages`) com **até 8 etapas por página** e **no máximo 2 páginas por trilha**:
     - `factors` (8 etapas): **1 página** (`[8]`)
     - `powers` (12 etapas): **2 páginas** (`[6, 6]`)
     - `percent` (15 etapas): **2 páginas** (`[8, 7]`)
     - `fractions` (16 etapas): **2 páginas** (`[8, 8]`)
     - `decimals` (16 etapas): **2 páginas** (`[8, 8]`)
   - Não expõe nenhuma resposta além dos próprios exemplos das etapas.
2. **Decisão registrada para trilhas sem cartões de exemplo (`addition`, `subtraction`, `multiplication`, `division`):**
   - As 4 trilhas básicas não possuem cartões de exemplo no i18n; portanto, **não oferecem** o botão `"Imprimir lembretes"` nem em *Gerar folhas* nem em *Ponto de partida*. Decisão registrada em `docs/03-regras-negocio.md` (§14.4) e `docs/04-design-system.md` (§4.3).
3. **Pontos de entrada na interface (`src/routes/+page.svelte` e `src/routes/worksheets/+page.svelte`):**
   - Em **Ponto de partida** (Home), ao lado de `"No papel"`, aparece `"Imprimir lembretes"` (`placement-reminders-<track>`) apenas para as 5 trilhas com exemplos, navegando para `/worksheets?remindersTrack=<track>`.
   - Em **Gerar folhas** (`/worksheets?tab=generate`), ao lado de `"Gerar e imprimir"`, aparece `"Imprimir lembretes"` (`generate-print-reminders-btn`) apenas quando a trilha selecionada tem exemplos.
   - A impressão reutiliza a neutralização de título (`document.title = " "`) e URL (`history.replaceState(..., "", "/")`) da Fase 14 e omite a dica A5 de "2 páginas por folha" (pois lembretes saem em A4 retrato).

---

## 2. Matriz Item -> Implementação -> Teste

| Item da Especificação | Implementação | Cobertura de Teste |
| :--- | :--- | :--- |
| 1. Impressão separada A4 retrato P&B (`@page reminders`, `margin: 0`, padding `15 mm`) | `src/app.css`, `src/lib/ui/RemindersDoc.svelte` | Playwright `e2e/phase16-reminders.spec.ts` (`@page reminders` com `margin: 0` e `size: a4`, MediaBox A4 retrato `595,28 × 841,89 pt` ± 1 pt) |
| 2. Nome e exemplo de cada etapa via i18n + renderização por `FractionText` (frações, lacunas, `<sup>`, `√`) | `src/lib/print/reminders.ts`, `src/lib/ui/RemindersDoc.svelte`, `src/lib/i18n/locales/pt-BR.json` | Vitest `src/lib/print/phase16-reminders.spec.ts` (`factors`, `fractions`, `powers`) + Playwright `e2e/phase16-reminders.spec.ts` |
| 3. Até 8 etapas por página e no máximo 2 páginas por trilha | `planReminderPages` em `src/lib/print/reminders.ts` | Vitest (`8 => [8]`, `12 => [6,6]`, `15 => [8,7]`, `16 => [8,8]`) + Playwright PDF real (`factors`: 1p; `fractions`, `decimals`, `percent`, `powers`: 2p; zero estouro) |
| 4. Trilhas sem exemplo (`addition`, `subtraction`, `multiplication`, `division`) sem botão + decisão registrada | `trackHasReminders` em `src/lib/print/reminders.ts`, `src/routes/+page.svelte`, `src/routes/worksheets/+page.svelte`, `docs/03-regras-negocio.md` §14.4, `docs/04-design-system.md` §4.3 | Vitest + Playwright (botão ausente nas 4 trilhas básicas na Home e em Gerar folhas; presente nas 5 trilhas com exemplos) |
| 5. Botão `"Imprimir lembretes"` em Gerar folhas e em Ponto de partida ao lado de `"No papel"` | `src/routes/+page.svelte`, `src/routes/worksheets/+page.svelte` | Playwright `e2e/phase16-reminders.spec.ts` (fluxo completo a partir da Home e de Gerar folhas, zero requisições externas e zero erros de página) |
| 6. Sem respostas além dos exemplos; regressão zero | `RemindersDoc.svelte` + suíte completa | `pnpm verify` (14/14, 81 Vitest + Rust) + `pnpm test:e2e` (14/14) + WebView2 `scripts/print-probe.mjs` (3/3) |

---

## 3. Binário de Teste Atualizado (`D:\degrau-teste\degrau-app.exe` — Fases 14 + 15 + 16 em A4 Retrato)

- **Canal:** teste (`pnpm tauri build --no-bundle`, sem `DEGRAU_CHANNEL`, sem instaladores).
- **Arquivo:** `D:\degrau-teste\degrau-app.exe` (`19.278.336` bytes — idêntico byte a byte a `D:\degrau\target\release\degrau-app.exe`).
- **SHA-256:** `E16775ED1F7895C4E80F9343E744711CA03E271CE0778779E21CEB2D289AE910`
- **Prova estática de `"Degrau (teste)"`:** em `0x46C85`, `48 B9 20 28 74 65 73 74 65 29 48 89 48 06 48 B9 44 65 67 72 61 75 20 28 48 89 08` (`movabs rcx, " (teste)"` + `movabs rcx, "Degrau ("`, compondo `"Degrau (teste)"`).
