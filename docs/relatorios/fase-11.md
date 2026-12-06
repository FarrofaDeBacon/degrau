# Relatório da Fase 11 — Trilha Decimais

**Branch:** `fase-11-decimais`  
**Base:** `main` (`4f5a228` / `v0.11.0-fase10`)  
**Versão:** `0.12.0`  
**Status:** Concluída, verificada e pronta para revisão via Pull Request #13 (sem instaladores, sem tag e sem merge até aprovação do Diretor)

---

## 1. Resumo Executivo

A Fase 11 entregou a 7ª trilha completa do Degrau — **Decimais (`decimals`)**, com 16 etapas progressivas (`decimals.01` a `decimals.16`) e o novo formato de resposta decimal (`Answer::Decimal { units, scale }`) em aritmética inteira exata (sem float), notação brasileira com vírgula e forma canônica única.

A entrega mantém **zero novas migrações SQLite** (esquema permanece na versão `4`), **zero novas dependências** (Rust e JS), `capabilities/default.json` em `["core:default"]`, e preservação **bit-a-bit** das 54 etapas anteriores (v1: 30, v2: 8, v3: 16). A pasta real `%APPDATA%\com.degrau.desktop` do `0.9.0` em uso real não foi lida, aberta, modificada nem tocada em nenhum momento.

### Matriz de Cobertura (Item → Teste)

| Item da Especificação (Fase 11) | Status | Evidência / Teste que Cobre |
| :--- | :--- | :--- |
| ADR-0012 (`0012-formato-decimal-forma-canonica-e-notacao.md`), `docs/03` (§22 e §23), `docs/05-roadmap.md` | Entregue | `docs/decisions/0012-...md`, `docs/03-regras-negocio.md`, `docs/05-roadmap.md` |
| `Answer::Decimal { units, scale }`, `AnswerKind::Decimal`, `SnapshotAnswer::Decimal`, `expected_display` com vírgula | Entregue | `phase11_decimals_engine_tests::canonical_decimal_*`, `phase11_decimals_persistence_tests::decimals_screen_paper_*`, `contracts::tests` |
| `canonical_decimal(units, scale)` (zeros à direita, inteiros, `0,x`, valores grandes, rejeição de inválidos) | Entregue | `crates/core/tests/phase11_decimals_engine_tests.rs::canonical_decimal_covers_trailing_zeros_integers_small_large_and_rejects_invalid` |
| `check_answer` / `check_answer_detailed` decimal e inteiro em etapas `decimals` (vírgula, ponto, `",5"`, zeros à direita/esquerda, fração recusada, entradas inválidas, 10+ dígitos, nunca `NotSimplified`) | Entregue | `crates/core/tests/phase11_decimals_engine_tests.rs::check_answer_decimal_full_matrix_and_coherence` |
| Geradores `decimals.01..16` (16 etapas × 1.000 seeds × 20 questões = 320.000 questões), aritmética inteira escalada independente, todas as restrições, determinismo, variação por seed, `layout`, `error_tags` | Entregue | `crates/core/tests/phase11_decimals_engine_tests.rs::decimals_16_stages_1000_seeds_exhaustive_independent_scaled_integer_validation` |
| `ENGINE_VERSION = 4`; goldens v1 (30), v2 (8) e v3 (16) intactos; novo golden v4 congelado (`engine_v4_decimals.json`) | Entregue | `engine_tests::golden_snapshot_matches_frozen_engine_v1_output`, `phase9_factors_engine_tests::golden_snapshot_matches_engine_v2_factors_output`, `phase10_fractions_engine_tests::golden_snapshot_matches_engine_v3_fractions_output`, `phase11_decimals_engine_tests::golden_snapshot_matches_engine_v4_decimals_output` |
| Metas iniciais (`01..02=12`, `03..07,10..12=20`, `08..09,13..16=35`), apertada, piso e Ritmo (`70` etapas × `2` × `4` = `560` combinações) | Entregue | `levels_and_progress_tests::all_30_stages_match_official_levels_table_and_navigation` (70 etapas), `phase8_real_use_tests::scaled_goal_seconds_exhaustive_table_matches_independent_reference` |
| Pré-requisitos (`addition >= 07`, `subtraction >= 07`, `multiplication >= 06`, `division >= 03`), `track_locked` nos 4 pontos de entrada e liberação manual pelos pais | Entregue | `crates/store-sqlite/tests/phase11_decimals_persistence_tests.rs::decimals_prerequisites_all_four_guards_and_manual_unlock` |
| Persistência: snapshot de folha `decimal` reimprime e corrige idêntico (`answers` e `marks`), painel com etiquetas novas (`decimal_fraction`, `decimal_add`, `decimal_shift`, `decimal_mul`, `decimal_div`) e backup/restauração roundtrip | Entregue | `crates/store-sqlite/tests/phase11_decimals_persistence_tests.rs::decimals_screen_paper_answers_and_marks_panel_tags_and_backup_roundtrip` |
| Entrada decimal no frontend (`NumericInput` vírgula/ponto → vírgula, máx. 1 separador e 9 dígitos), tecla `,` no `NumericKeypad` somente para `decimal`, rótulo `"Escreva com vírgula"` e rótulo de inteiro em `01`/`02` | Entregue | `src/routes/phase11.spec.ts` + `e2e/smoke.spec.ts` (Fase 11) |
| `FractionText` não altera decimais com vírgula (`24` prompts reais) e continua empilhando `__/10` e `__/100` | Entregue | `src/routes/phase11.spec.ts` + `e2e/smoke.spec.ts` (Fase 11) |
| 16 etapas, 16 exemplos exatos em `pt-BR.json`, 5 novas etiquetas de erro, zero linguagem culpabilizante | Entregue | `src/routes/phase11.spec.ts` |
| Folha A4 P&B (20 questões, 2 colunas × 10 linhas, 1 página exata), caixa `Exemplo` e gabarito legível + zero rede + zero erros de página | Entregue | `e2e/smoke.spec.ts` (8/8 fluxos E2E verdes) |
| Versão `0.12.0` alinhada, 51 contratos IPC, 0 cores hardcoded, 0 mocks no build, 0 migrações novas, 0 dependências novas | Entregue | `pnpm verify` (13/13), `src-tauri/src/contracts.rs`, `src/lib/data/contracts.spec.ts` |

---

## 2. Decisões e ADRs

- **ADR-0012 (`0012-formato-decimal-forma-canonica-e-notacao.md`):** formaliza `Answer::Decimal { units, scale }` em aritmética inteira exata (zero float), `canonical_decimal(units, scale)`, notação brasileira com vírgula, aceitação tolerante na digitação (`1,25`, `1.25`, `,5`, `0,50`, `2,0`, `00,5`) sem `NotSimplified` e com recusa explícita de frações (`1/2`) como resposta decimal, rejeição defensiva de entradas malformadas/10+ dígitos, `ENGINE_VERSION = 4` preservando as 54 etapas v1–v3, e exibição da tecla `","` exclusivamente quando `answer_kind === "decimal"`.
- **Sem migração SQLite** (`CURRENT_MAX_MIGRATION = 4`) e **sem dependências novas** (Rust ou JS). `capabilities/default.json` mantido em `["core:default"]`.

---

## 3. Alterações Principais

- **Core Rust (`crates/core`):**
  - `engine/question.rs`: `Answer::Decimal { units, scale }`, `format_decimal_units`, `canonical_decimal`, `parse_decimal_input` e atualização de `check_answer_detailed` (incluindo aceitação de `"2,0"` em respostas inteiras de etapas `decimals` sem afetar as demais trilhas).
  - `engine/stage.rs`, `engine/mod.rs`, `engine/generators/decimals.rs`: `Track::Decimals` (`16` etapas, total `7` trilhas / `70` etapas), `ENGINE_VERSION = 4`, geradores puros em aritmética inteira para `decimals.01..16` (com ordem aleatória de fatores em `decimals.12`).
  - `levels/mod.rs`: `Track::Decimals` no catálogo com pré-requisitos `[addition >= 7, subtraction >= 7, multiplication >= 6, division >= 3]` e metas oficiais.
  - `domain/mod.rs`, `services/{block,placement}.rs`: `AnswerKind::Decimal` e `SnapshotAnswer::Decimal`.
- **Contratos & Versão (`0.12.0`):** `src-tauri/src/contracts.rs`, fixtures JSON de contrato (51 comandos, 7 trilhas), `types.ts` e mocks DEV (`mock-backend.ts`, `mock-system-repository.ts`, `mock-backup-repository.ts`, `mock-report-repository.ts`).
- **Frontend (`src`):**
  - `NumericInput.svelte` e `NumericKeypad.svelte`: modo `allowDecimal` (ponto exibido como vírgula, 1 separador, até 9 dígitos; tecla `","` exibida exclusivamente para `decimal`).
  - `block/+page.svelte`, `placement/+page.svelte`, `WorksheetGradeForm.svelte`, `src/routes/+page.svelte`: rótulo calmo `"Escreva com vírgula"`, suporte decimal na tela e correção de folhas, ícone dedicado para Decimais.
  - `src/lib/i18n/locales/pt-BR.json` e `src/lib/panel/format.ts`: `track.decimals`, 16 nomes de etapa, 16 exemplos exatos e 5 novas etiquetas (`decimal_fraction`, `decimal_add`, `decimal_shift`, `decimal_mul`, `decimal_div`).

---

## 4. Verificação

- **`pnpm verify`**: **13/13 PASSOU** (`0.12.0`, `svelte-check` 0 erros / 0 avisos, `prettier --check` + `eslint`, 0 cores hardcoded em 27 `.svelte`, Vitest 9/9 arquivos / 58/58 testes, `vite build`, 0 mocks no build, `check-offline`, `test-check-offline`, `check-migrations`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, capabilities `["core:default"]`, `cargo test --workspace` 100% verde incluindo 320.000 questões decimais + 320.000 frações + 160.000 múltiplos/divisores + goldens v1/v2/v3/v4).
- **`pnpm test:e2e`**: **8/8 PASSOU** (7 fluxos anteriores + novo fluxo E2E da Fase 11 com `decimals.01` empilhando `__/10`, `StageIntroCard` uma vez, `decimals.05` aceitando `"1,3"` e `"1.3"`, tecla `","`, folha A4 em **exatamente 1 página** com gabarito legível, zero requisições externas e zero `pageerror`).
- **`pnpm tauri build --no-bundle`**: binário release compilado com sucesso, **sem gerar instaladores**.

---

## 5. Como Testar

1. Revisar o PR #13 e os checks do CI (3/3 verdes).
2. Localmente na branch `fase-11-decimais` (`pnpm dev`, ou binário com `DEGRAU_DATA_DIR` temporário — nunca `%APPDATA%\com.degrau.desktop`):
   - Criar aluno, conferir a 7ª trilha **Decimais** bloqueada, liberar no **Painel dos pais** com PIN.
   - Em `decimals.01`, confirmar `StageIntroCard` na 1ª vez, fração `__/10` empilhada e teclado numérico sem `,`.
   - Em `decimals.05`, confirmar rótulo `"Escreva com vírgula"`, tecla `,` no teclado na tela e conversão de `.` para `,` ao digitar `"1.3"`.
   - Gerar 1 folha A4 de `decimals.05` e conferir caixa `Exemplo`, 20 questões em 1 página A4 e gabarito separado.

---

## 6. Pendências e Riscos

- **Nenhum instalador `.exe`/`.msi` foi gerado** e a tag `v0.12.0-fase11` ainda **não** foi criada; ambos aguardam aprovação explícita do Diretor no PR #13.
- A pasta real `%APPDATA%\com.degrau.desktop` permanece intocada.

---

## 7. Fechamento

- **Tag:** pendente de aprovação do Diretor (`v0.12.0-fase11` será criada somente após aprovação e merge do PR #13).
- **DoD:** código, documentação, ADR-0012, `pnpm verify` (13/13), `pnpm test:e2e` (8/8) e `pnpm tauri build --no-bundle` verificados.
