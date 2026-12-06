# Relatório da Fase 10 — Trilha Frações

**Branch:** `fase-10-fracoes`  
**Base:** `main` (`8db887c` — Fase 9 + Isolamento de dados de desenvolvimento)  
**Versão:** `0.11.0`  
**Status:** Concluída, verificada e pronta para revisão via Pull Request #12 (sem instaladores, sem tag e sem merge até aprovação do Diretor)

---

## 1. Resumo Executivo

A Fase 10 entregou a 6ª trilha completa do Degrau — **Frações (`fractions`)**, composta por 16 etapas progressivas (`fractions.01` a `fractions.16`) cobrindo frações equivalentes, simplificação, operações com mesmo denominador, números mistos, operações com denominadores diferentes (múltiplo e MMC), multiplicação (fração × fração e inteiro × fração) e divisão de frações.

Toda a arquitetura foi entregue com **zero novas migrações SQLite** (esquema permanece na versão `4`, aberto desde a Fase 9), **zero novas dependências** (Rust e JS), `capabilities/default.json` mantido em `["core:default"]`, e preservação **bit-a-bit** das 38 etapas anteriores (30 v1 + 8 v2). A pasta real `%APPDATA%\com.degrau.desktop` do `0.9.0` em uso real não foi lida, aberta, modificada nem tocada em nenhum momento.

### Matriz de Cobertura

| Entrega | Status | Evidência principal |
| :--- | :--- | :--- |
| ADR-0011 (formatos `Fraction`/`Mixed`, `canonical()`, `check_answer_detailed()`, `FractionText`, `ENGINE_VERSION = 3`) | Entregue | `docs/decisions/0011-formatos-fracao-misto-forma-canonica-e-renderizacao.md` |
| Formatos de resposta no core (`Answer::Fraction`, `Answer::Mixed`, `AnswerKind::Fraction`, `AnswerKind::Mixed`) | Entregue | `crates/core/src/engine/question.rs`, `crates/core/src/domain/mod.rs` |
| Normalizador `canonical(num, den)` e verificador detalhado `check_answer_detailed()` (`Correct` / `Wrong` / `NotSimplified` / `WrongFormat`) | Entregue | `crates/core/src/engine/question.rs`, `phase10_fractions_engine_tests.rs` |
| Tag `not_simplified` em `attempt.error_tag` (agregada no Painel) e campo aditivo `reason` em `ReviewItem` e `WorksheetReviewItem` | Entregue | `crates/core/src/services/{block,worksheets}.rs`, `phase10_fractions_persistence_tests.rs` |
| Motor v3 (`ENGINE_VERSION = 3`), `Track::Fractions` (16 etapas `fractions.01..16`), catálogo (6 trilhas, 54 etapas), pré-requisitos (`factors >= 06`, `mul >= 05`, `div >= 03`) e metas de tempo | Entregue | `crates/core/src/engine/generators/fractions.rs`, `crates/core/src/levels/mod.rs` |
| Preservação bit-a-bit de v1 (30 etapas) e v2 (8 etapas) + novo golden v3 (16 etapas) | Entregue | `golden/engine_v1_blocks.json` (intacto), `golden/engine_v2_factors.json` (intacto), `golden/engine_v3_fractions.json` |
| Renderização visual empilhada acessível (`FractionText.svelte` + `fraction-parser.ts`) sem cores hardcoded | Entregue | `src/lib/ui/FractionText.svelte`, `src/lib/ui/fraction-parser.ts`, `src/app.css` |
| Entrada única com prévia empilhada ao vivo, teclas `/` e `Espaço` no `NumericKeypad` somente para `fraction`/`mixed`, rótulos calmos e revisão diferenciada | Entregue | `NumericInput.svelte`, `NumericKeypad.svelte`, `block/+page.svelte`, `placement/+page.svelte`, `WorksheetGradeForm.svelte`, `worksheets/grade/+page.svelte` |
| Folha A4 P&B com frações empilhadas, caixa `Exemplo` empilhada e 1 página exata + gabarito e relatório do painel empilhados | Entregue | `PrintableWorksheetDoc.svelte`, `AnswerKeyDoc.svelte`, `PrintableReportDoc.svelte`, `panel/+page.svelte`, `e2e/smoke.spec.ts` |
| 16 nomes de etapa, 16 exemplos exatos em `pt-BR.json`, 8 novas tags de erro no Painel dos Pais e zero linguagem culpabilizante | Entregue | `src/lib/i18n/locales/pt-BR.json`, `src/lib/panel/format.ts`, `src/routes/phase10.spec.ts` |
| Alinhamento de versão `0.11.0`, 51 contratos IPC, fixtures JSON e mocks DEV | Entregue | `src-tauri/src/contracts.rs`, `src/lib/data/fixtures/contracts/*.json`, `src/lib/data/mock-backend.ts` |

---

## 2. Decisões e ADRs

- **ADR-0011 (`0011-formatos-fracao-misto-forma-canonica-e-renderizacao.md`):** formaliza os novos formatos `Answer::Fraction` e `Answer::Mixed` (e `AnswerKind::Fraction` / `AnswerKind::Mixed`), o normalizador `canonical(num, den)`, o verificador defensivo `check_answer_detailed` (`Correct` / `Wrong` / `NotSimplified` / `WrongFormat`, sem `panic`, máximo 6 dígitos por componente, espaços ao redor de `/` normalizados), a tag `not_simplified` gravada em `attempt.error_tag` (separada por vírgula e já suportada pelo agregador `get_common_errors`), o campo aditivo `reason` em `ReviewItem` e `WorksheetReviewItem`, a renderização puramente visual `FractionText` e o incremento `ENGINE_VERSION = 3`.
- **Nenhuma migração SQLite nova:** `CURRENT_MAX_MIGRATION` permanece em `4` e as migrações `0001`–`0004` permanecem congeladas e intactas.
- **Zero dependências novas** (Rust e JS). `capabilities/default.json` mantido em `["core:default"]`.

---

## 3. Alterações Principais

- **Core Rust (`crates/core`):**
  - `engine/question.rs`: `Answer::Fraction`, `Answer::Mixed`, `Display`, `canonical(num, den)`, `IncorrectReason`, `AnswerVerdict`, `parse_rational_input`, `check_answer_detailed` e wrapper `check_answer`.
  - `engine/stage.rs`, `engine/mod.rs`, `engine/generators/fractions.rs`: `Track::Fractions` (`16` etapas, total `54` etapas em `6` trilhas), `ENGINE_VERSION = 3`, gerador completo das 16 etapas com ordem aleatória de fatores na etapa `15`.
  - `levels/mod.rs`: inclusão de `Track::Fractions` no `track_catalog()` com pré-requisitos `[factors >= 6, multiplication >= 5, division >= 3]` e metas de tempo (`01=12s`, `02..=09=20s`, `10..=16=35s`).
  - `domain/mod.rs`, `services/{block,placement,worksheets}.rs`: `AnswerKind::{Fraction, Mixed}`, `SnapshotAnswer::{Fraction, Mixed}`, `reason` aditivo em revisão de tela e papel, e gravação da tag `"not_simplified"` em `attempt.error_tag`.
- **IPC / Contratos (`src-tauri`):**
  - Versão alinhada para `0.11.0`, contratos de 6 trilhas em `src-tauri/src/contracts.rs` e atualização das fixtures JSON (51 comandos validados).
- **Frontend Svelte 5 (`src`):**
  - `src/lib/ui/fraction-parser.ts` e `src/lib/ui/FractionText.svelte`: frações empilhadas, números mistos, lacunas interativas/impressão (`__`) e `aria-label` acessível em português.
  - `NumericInput.svelte` e `NumericKeypad.svelte`: suporte a `allowFraction` (dígitos, no máximo uma `/` e um espaço; teclas `/` e `Espaço` exibidas exclusivamente para `fraction` e `mixed`).
  - `block/+page.svelte` e `placement/+page.svelte`: prompt empilhado, rótulo calmo de formato esperado, prévia empilhada ao vivo abaixo do campo, e revisão com mensagens calmas para `not_simplified` e `wrong_format`.
  - `PrintableWorksheetDoc.svelte`, `AnswerKeyDoc.svelte`, `WorksheetGradeForm.svelte`, `worksheets/grade/+page.svelte`, `PrintableReportDoc.svelte`, `panel/+page.svelte`, `StageIntroCard.svelte`, `src/routes/+page.svelte`, `src/app.css`: renderização empilhada em toda a jornada (tela, revisão, correção de folhas, folha A4 P&B de 1 página, gabarito, Painel dos Pais e relatório imprimível).
  - `src/lib/i18n/locales/pt-BR.json` e `src/lib/panel/format.ts`: trilha `Frações`, 16 nomes de etapa, 16 exemplos resolvidos exatos, 8 tags (`equiv`, `simplify`, `frac_same_den`, `mixed`, `frac_lcm`, `frac_mul`, `frac_div`, `not_simplified`) e mensagens calmas.
- **Documentação:** `docs/decisions/0011-...md`, `docs/03-regras-negocio.md`, `docs/05-roadmap.md`, `README.md`, `docs/relatorios/fase-10.md`, `docs/relatorios/README.md`.

---

## 4. Verificação

- **`pnpm verify`**: **13/13 PASSOU** (versões `0.11.0`, `svelte-check` 0 erros / 0 avisos, `prettier --check` + `eslint`, 0 cores hardcoded em 27 componentes `.svelte`, Vitest 8/8 arquivos / 52/52 testes, `vite build`, 0 mocks no build de produção, `check-offline`, `test-check-offline`, `check-migrations` com `0001`–`0004` intactas, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, capabilities `["core:default"]`, e `cargo test --workspace` 100% verde).
- **`pnpm test:e2e`**: **7/7 PASSOU** (todos os 6 fluxos anteriores + novo fluxo E2E da Fase 10 cobrindo desbloqueio de Frações com PIN, `StageIntroCard` com fração empilhada, teclas `/` e `Espaço` + prévia empilhada ao vivo, resposta não simplificada gerando `"O valor está certo. Falta simplificar."`, número misto com prévia empilhada, geração de folha A4 de `fractions.05` com PDF de **exatamente 1 página**, zero requisições externas e zero `pageerror`).
- **`pnpm tauri build --no-bundle`**: binário release compilado com sucesso, **sem gerar instaladores** (`.exe`/`.msi`).
- **Suítes de teste da Fase 10:**
  - `crates/core/tests/phase10_fractions_engine_tests.rs`: tabela exaustiva de `canonical()`, matriz completa de `check_answer_detailed()` e coerência com `check_answer()`, validação matemática independente sobre **16 etapas × 1.000 seeds × 20 questões = 320.000 questões**, ordem aleatória na etapa `15`, golden v1 intacto, golden v2 intacto e golden v3 congelado (`crates/core/tests/golden/engine_v3_fractions.json`).
  - `crates/store-sqlite/tests/phase10_fractions_persistence_tests.rs`: pré-requisitos de `fractions`, guarda `track_locked` nos 4 pontos de entrada, liberação manual pelo painel, tag `not_simplified` gravada em `attempt.error_tag` e agregada em `get_common_errors`, `reason` (`NotSimplified`, `WrongFormat`, `Wrong`) na tela e no papel, reimpressão e correção de folha com frações, e roundtrip completo de backup/restore.
  - `src/routes/phase10.spec.ts`: `FractionText` validado em **32 prompts reais** (frações simples, mistos, lacunas `__`, operadores e `aria-label`), `NumericKeypad` mostrando `/` e `Espaço` somente para `fraction`/`mixed`, `NumericInput` sanitizando entrada única, `PrintableWorksheetDoc` com caixa `Exemplo` empilhada e validação completa das 16 etapas/exemplos/8 tags e zero linguagem culpabilizante em `pt-BR.json`.

---

## 5. Como Testar

1. Revisar o PR #12 e confirmar os checks do CI (3/3 verdes).
2. Localmente na branch `fase-10-fracoes`, rodar `pnpm dev` (ou o executável de desenvolvimento isolado em `DEGRAU_DATA_DIR`, nunca na pasta real):
   - Criar um aluno, conferir a 6ª trilha **Frações** bloqueada com cadeado e pré-requisitos listados.
   - Abrir **Painel dos pais**, criar PIN e liberar **Frações** em **Trilhas liberadas**.
   - Praticar etapas de frações, conferindo `StageIntroCard` empilhado, teclas `/` e `Espaço`, prévia empilhada ao vivo e a revisão calma `"O valor está certo. Falta simplificar."`.
   - Em **Folhas para imprimir**, gerar 1 folha de **Frações** e verificar a caixa **Exemplo** empilhada, as 20 frações em 2 colunas em 1 página A4 e o gabarito separado.

---

## 6. Pendências e Riscos

- **Nenhum instalador `.exe`/`.msi` foi gerado** e a tag `v0.11.0-fase10` ainda **não** foi criada; ambos aguardam aprovação explícita do Diretor no PR #12.
- A validação visual de impressão física no WebView2 real na `0.11.0` ocorrerá somente após aprovação do Diretor e encerramento da janela de uso real da `0.9.0`.
- A pasta `%APPDATA%\com.degrau.desktop` não foi tocada em nenhuma etapa desta fase.

---

## 7. Fechamento

- **Tag:** pendente de aprovação do Diretor (`v0.11.0-fase10` será criada somente após aprovação e merge do PR #12).
- **DoD:** código, documentação, ADR-0011, `pnpm verify` (13/13), `pnpm test:e2e` (7/7) e `pnpm tauri build --no-bundle` verificados.
