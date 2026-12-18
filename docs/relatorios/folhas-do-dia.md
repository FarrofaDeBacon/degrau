# Relatório PR B — Botões nos Cartões da Home e Sugestão Automática de Folhas (`feat/folhas-do-dia`)

**Branch:** `feat/folhas-do-dia`
**Base:** `feat/pdf-folhas` (`446d1be`) — rebase para `main` após merge do PR #23
**Versão:** `0.15.0` (sem incremento de versão, sem tag, sem instaladores — pré-release `0.16.0`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Este PR (PR B da frente pré-release `0.16.0`) adiciona geração e exportação direta de folhas nos cartões da Home e o plano automático de folhas do dia, sem migração SQL (`schema_version = 4` congelado), sem novas dependências e mantendo 100% offline:

1. **Cartões de trilha na Home (`/`)**:
   - Em cada trilha liberada (*Treino livre*), além de **Iniciar bloco**, o cartão agora exibe **Folha de hoje** (imprime / abre prévia), **PDF** (exporta direto para a pasta de PDFs com banner calmo e **Copiar caminho**) e a ação secundária recolhida **Mais opções → Gerar nova folha**.
   - Mostra **Etapa atual** e a sugestão diária (`Hoje: 1 folha · ≈ X min`, `Hoje: N folhas · ≈ X min`, `Sem folha hoje (definido pelos pais)` quando manual = `0` com botão **Imprimir 1 extra**, ou `Faça o ponto de partida primeiro` quando ainda não há trilhas elegíveis).
   - Trilhas bloqueadas não exibem os botões de folha nem de PDF.
2. **Reuso determinístico de pendentes do dia (`prepare_today_sheets`, transação única)**:
   - Pendente do dia = folha de treino (`Practice`), `status = pending`, mesma trilha, mesma etapa atual e criada no dia local do fuso informado.
   - **Folha de hoje** / **PDF**: reaproveita até `n` pendentes mais antigas e cria apenas a diferença (`n - reused`).
   - **Gerar nova folha** (`force_new = true`): cria `n` novas sem reaproveitar pendentes.
3. **Sugestão automática no Core (`allocate_auto_paper_sheets`, função pura)**:
   - `daily_block_count` agora aceita de **1 a 6** (padrão `3`, mudança autorizada pelo Diretor), respeitado também em `get_daily_plan`.
   - Total restante = `daily_block_count - blocos_concluídos_hoje` (piso `0`, considerando tela e papel).
   - Distribui entre trilhas elegíveis (liberada, com progresso, não concluída) usando o mesmo algoritmo de `next_track` repetidamente: menor etapa primeiro, prática mais antiga no desempate e nunca a mesma trilha em duas escolhas seguidas quando houver `>= 2` elegíveis.
   - Minutos estimados por folha = `ceil(meta efetiva por questão com Ritmo × 20 / 60)`.
4. **Painel dos Pais (`/panel`, protegido por token)**:
   - Nova seção **Folhas e blocos por dia** por aluno: botões de **1 a 6** blocos por dia e seletor por operação (**Automático** ou **0 a 5 folhas**, persistido em `setting["sheets_per_day:<student_id>:<track>"]` e preservado em backup/restauração).

---

## 2. Decisões e ADRs

- **[ADR-0019](../decisions/0019-plano-folhas-do-dia.md)** (criado antes do código): especifica faixa `1..=6` de `daily_block_count`, algoritmo puro de alocação automática `allocate_auto_paper_sheets`, chave `sheets_per_day:<student_id>:<track>` sem migração SQL e regra de reuso em transação única de `prepare_today_sheets`.

---

## 3. Alterações Principais

- **Core Rust**: `crates/core/src/domain/mod.rs` (`PaperPlan`, `PaperPlanTrack`, `PaperPlanSource`, `PendingTodayWorksheet`, `PrepareTodaySheetsResult`), `crates/core/src/services/daily.rs` (`DAILY_BLOCK_COUNT_MIN..=MAX = 1..=6`, `allocate_auto_paper_sheets`, `count_allocated_sheets`), `crates/core/src/services/worksheets.rs` (`get_paper_plan`, `prepare_today_sheets`, `set_track_sheets_per_day`, `sheets_per_day_setting_key`), `crates/core/src/lib.rs`.
- **Tauri IPC & Contratos (58 contratos)**: `src-tauri/src/commands/worksheets.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/contracts.rs` e 3 fixtures JSON em `src/lib/data/fixtures/contracts/` (`get_paper_plan.json`, `prepare_today_sheets.json`, `set_track_sheets_per_day.json`).
- **Frontend & Mocks DEV**: `src/lib/data/types.ts`, `daily-repository.ts`, `tauri-daily-repository.ts`, `mock-daily-repository.ts`, `worksheet-repository.ts`, `tauri-worksheet-repository.ts`, `mock-worksheet-repository.ts`, `mock-backend.ts`, `contracts.spec.ts`, `src/lib/ui/SessionCard.svelte`, `src/routes/+page.svelte`, `src/routes/panel/+page.svelte`, `src/lib/i18n/locales/pt-BR.json`.
- **Documentação**: `docs/decisions/0019-plano-folhas-do-dia.md`, `docs/guia-de-uso.md`, `README.md`, `docs/relatorios/folhas-do-dia.md` e `docs/relatorios/README.md`.

---

## 4. Verificação

- **`pnpm verify` (14/14 passos):** verificado localmente antes do push (incluindo `check-versions = 0.15.0`, `check-channel`, `svelte-check`, `prettier` + `eslint`, `0` cores hardcoded, Vitest, build sem mocks, `check-offline`, `check-migrations`, `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace`).
- **`pnpm test:e2e` (17/17 specs Playwright):** todos verdes com `0` requisições externas e `0` erros de página.

---

## 5. Matriz de Cobertura (Item -> Teste)

| Requisito (PR B) | Teste(s) que cobrem |
| :--- | :--- |
| ADR-0019 criado antes do código; sem migração SQL e sem dependência nova | `docs/decisions/0019-plano-folhas-do-dia.md`, `scripts/check-migrations.js`, `scripts/check-offline.js` |
| `daily_block_count` aceita `1..=6` (padrão `3`), rejeita `0` e `7`; `get_daily_plan` respeita nova faixa | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs`, `crates/store-sqlite/tests/paper_plan_today_sheets_tests.rs` |
| Alocação automática em tabela (`1..=6` blocos × `1..=5` trilhas), nenhuma trilha repetida em sequência, prioridade por menor etapa e prática mais antiga | `crates/store-sqlite/tests/paper_plan_today_sheets_tests.rs::allocate_auto_paper_sheets_exhaustive_table_and_no_consecutive_repeats` |
| Blocos já feitos hoje reduzem restante (piso `0`); trilha concluída excluída; sem elegíveis => `0` e aviso calmo; Ritmo altera minutos estimados | `crates/store-sqlite/tests/paper_plan_today_sheets_tests.rs::paper_plan_auto_allocation_completed_tracks_pace_and_no_eligible`, `src/lib/ui/paper-plan.spec.ts` |
| Reuso de pendentes mais antigas, criação só da diferença, `force_new`, `printed_count`, virada do dia em `tz = -180, 0, +840`, trilha bloqueada e validação de `count` | `crates/store-sqlite/tests/paper_plan_today_sheets_tests.rs::prepare_today_sheets_reuses_creates_difference_force_new_and_respects_timezones` |
| Override no painel (`sheets_per_day:<student_id>:<track>`), validação de token e faixa `0..=5`, manual `0` => `Imprimir 1 extra`, preservação em backup/restauração | `crates/store-sqlite/tests/paper_plan_today_sheets_tests.rs::panel_overrides_validation_extra_sheet_and_backup_restore_roundtrip` |
| Contratos IPC (58 fixtures) e mocks DEV (`get_paper_plan`, `prepare_today_sheets`, `set_track_sheets_per_day`) | `src-tauri/src/contracts.rs`, `src/lib/data/contracts.spec.ts` |
| Cartões da Home (`Folha de hoje`, `PDF`, `Mais opções -> Gerar nova folha`, `Hoje: n folha(s) · ≈ X min`, bloqueada sem botões, manual `0` => `Imprimir 1 extra`, sem elegíveis) | `src/lib/ui/paper-plan.spec.ts`, `e2e/paper-plan.spec.ts` |
| Painel dos pais (`Folhas e blocos por dia`: `1..6` + `Automático`/`0..5` por operação) | `src/lib/ui/paper-plan.spec.ts`, `e2e/paper-plan.spec.ts` |
| Fluxo E2E completo (cartão -> prévia -> reuso na 2ª vez -> nova folha -> PDF -> painel altera -> zero rede e zero erros) | `e2e/paper-plan.spec.ts` |

---

## 6. Como Testar (`Degrau-Teste.bat`)

1. Feche qualquer janela aberta do Degrau e abra `D:\degrau-teste\Degrau-Teste.bat` (confira **"Degrau (teste)"** no título).
2. Na tela inicial, observe nos cartões das trilhas liberadas a linha **Hoje: … folha(s) · ≈ … min** e os botões **Folha de hoje**, **PDF** e **Mais opções → Gerar nova folha**.
3. Clique em **Folha de hoje** em uma operação, veja o código (ex.: `F-0001`), volte à tela inicial e clique novamente em **Folha de hoje**: a mesma folha pendente de hoje é reaproveitada sem duplicar.
4. Abra o **Painel dos pais**, vá em **Folhas e blocos por dia**, mude blocos por dia (de 1 a 6) e defina uma operação como `0` e outra como `2`; volte à tela inicial e confira o reflexo imediato nos cartões.

---

## 7. Pendências e Riscos

- Nenhuma pendência no escopo do PR B.
- PR C (`feat/relatorio-para-ia`) e o release `0.16.0` aguardam aprovação explícita do Diretor.
