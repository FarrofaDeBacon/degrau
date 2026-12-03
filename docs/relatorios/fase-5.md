# Relatório da Fase 5 — Modo Papel (Impressão e Correção)

**Branch:** `fase-5-modo-papel`
**Base:** `main` (`51084da` / `v0.5.0-fase4`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Todo o ciclo do **Modo Papel** previsto na Fase 5 (`docs/05-roadmap.md`) foi implementado dentro do escopo estrito (sem painel dos pais, sem backup, sem instalador final, sem novas dependências e com `capabilities/default.json` estritamente em `["core:default"]`):

- **Documentação atualizada** (conforme autorizado, sem alterar valores existentes):
  - `docs/02-modelo-dados.md`: detalhamento da tabela `worksheet`, formato canônico de `items_json` (`engine_version`, `stage_id`, `items` com `answer` `{ "kind": "integer", "value": n }` / `{ "kind": "quotient_remainder", "quotient": q, "remainder": r }`) e nota de integridade sobre `block_result.worksheet_id`.
  - `docs/03-regras-negocio.md`: adicionada a seção `14. Modo Papel: Especificação`.
  - `docs/04-design-system.md`: adicionada a seção `4.1 Especificação Numérica de Impressão (Modo Papel)`.
- **Migração `0003_worksheets.sql`**: tabela `worksheet` criada de forma estritamente aditiva (`0001_init.sql` e `0002_progress_and_blocks.sql` preservadas intactas — `check-migrations` verde), com UUID v7, timestamps UTC, soft-delete, único parcial `short_code WHERE deleted_at IS NULL` e índice `(student_id, status, created_at DESC) WHERE deleted_at IS NULL`.
- **Integridade `block_result.worksheet_id`**: conforme Regra 16 do `AGENTS.md`, `block_result` (criada em `0002`) não foi reconstruída; a verificação de existência e pertencimento da folha ao aluno ocorre no core dentro da transação de correção.
- **Core (`WorksheetStore` e `WorksheetService`)**:
  - `create_worksheets` (1..=5 folhas, 20 questões, seed distinta por folha, `short_code` sequencial `F-0001`..`F-10000` calculado em transação considerando inclusive soft-deleted, snapshot completo em `items_json`).
  - `create_placement_worksheet` (4 questões por etapa da 01 à última da trilha — 36/36/28/20 — com seed derivada por etapa via `SplitMix64`, `stage_id = NULL` na folha).
  - `get_worksheet_for_print` (lê sempre o snapshot, nunca regenera pelo motor e nunca expõe respostas, `expected_display`, `error_tags` nem `stage_id` por questão) e `get_answer_key` em comando separado.
  - `mark_worksheet_printed` (informativo, chamado no `afterprint`).
  - `grade_worksheet` (modos `answers` via `check_answer` e `marks` com `given_answer = NULL`; `attempt.elapsed_ms = NULL`; `total_seconds` `1..=7200`; `tz_offset_minutes` `-840..=840`; `progress_applied = (folha.stage_id == etapa_atual)`; promoção da `session` do dia para `origin = "mixed"` quando há tela + papel no mesmo dia; gravação atômica de `session` + `block_result` + 20 `attempt`s + `student_progress` + `worksheet.status = graded`).
  - `grade_placement_worksheet` (sem `total_seconds`, avalia via `evaluate_fixed_placement`, upsert de `student_progress` via `ProgressState::from_placement` sem criar `block_result`/`attempt`, marca folha como `graded`).
  - Extensão de `run_store_contract_suite` com `contract_worksheet_store`.
- **IPC Tauri e contratos (`src-tauri`)**: 8 novos comandos finos registrados (total **25 comandos** e **25 fixtures JSON** validadas por `cargo test` e Vitest).
- **Frontend (`src/`)**:
  - `WorksheetRepository` (port, `TauriWorksheetRepository` e `MockWorksheetRepository` restrito a `import.meta.env.DEV` e bloqueado pelo gate `check-no-mocks-in-build.js`).
  - Home atualizada com cartão **"Folhas para imprimir"** ("Gerar folhas", "Corrigir folhas" com contagem de pendentes, "Ver folhas") e botão **"No papel"** por trilha em "Ponto de partida".
  - `/worksheets`: listagem (código, tipo/etapa, data, status, vezes impressa, Reimprimir, Imprimir gabarito, Corrigir), geração (trilha, qualquer etapa da trilha com padrão na etapa atual, quantidade 1..5, "Gerar e imprimir") e prévia/impressão A4 P&B (`@page { size: A4 portrait; margin: 15mm; }`, 2 colunas × 10 linhas, `16pt`/`12pt`/`11pt`, `>= 40mm` por resposta, `"= ____ r ____"` na divisão com resto, cabeçalho completo na pág. 1 e compacto nas seguintes, gabarito em trabalho separado).
  - `/worksheets/grade`: lista de pendentes, modos "Digitar respostas" (`Enter`/`Tab`/`Shift+Tab`, sem gabarito) e "Marcar certo/errado" (`✓`/`✗`, atalhos `c`/`e`, gabarito inline), tempo total (minutos e segundos em `practice`; ausente em `placement`), botão "Corrigir e salvar" desabilitado até completar, diálogo de confirmação, resultado calmo com aviso quando `progress_applied = false` e revisão opcional das erradas.

---

## 2. Decisões e ADRs

- **Nenhum ADR novo necessário**: `serde_json = "1.0"` já era dependência de `crates/core/Cargo.toml` desde a Fase 0; zero novas dependências no Rust ou no frontend; `capabilities/default.json` permanece estritamente em `["core:default"]`; impressão implementada via CSS `@media print` + `window.print()` conforme ADR-0003.
- **`SnapshotAnswer` separado de `engine::Answer`**: criado `SnapshotAnswer` em `crates/core/src/domain/mod.rs` com `#[serde(tag = "kind", rename_all = "snake_case")]` para serializar `items_json` no formato exato de `docs/02-modelo-dados.md` (`{ "kind": "integer", "value": n }` e `{ "kind": "quotient_remainder", "quotient": q, "remainder": r }`) sem alterar `engine::Answer` nem o golden congelado da Fase 1.
- **`block_result.worksheet_id` sem reconstruir tabela**: seguindo a Regra 16 do `AGENTS.md`, a coluna criada em `0002` não recebeu reconstrução de tabela; a integridade referencial e o pertencimento da folha ao aluno são validados no core antes da escrita na transação de `grade_worksheet`.

---

## 3. Alterações Principais

- **Docs**: `docs/02-modelo-dados.md`, `docs/03-regras-negocio.md` (seção 14), `docs/04-design-system.md` (seção 4.1).
- **Migração & SQLite**: `crates/store-sqlite/migrations/0003_worksheets.sql`, `crates/store-sqlite/src/lib.rs`, `crates/store-sqlite/tests/phase3_screen_mode_tests.rs`, `crates/store-sqlite/tests/phase5_paper_mode_tests.rs`.
- **Core**: `crates/core/src/{domain/mod,store/mod,testing,lib}.rs`, `crates/core/src/services/{mod,block,daily,worksheets}.rs`.
- **Tauri**: `src-tauri/src/{lib,contracts}.rs`, `src-tauri/src/commands/{mod,worksheets}.rs`.
- **Frontend Data & Fixtures**: `src/lib/data/{types,index,worksheet-repository,tauri-worksheet-repository,mock-worksheet-repository,mock-backend,contracts.spec}.ts` e 8 novas fixtures JSON em `src/lib/data/fixtures/contracts/`.
- **Frontend UI & Rotas**: `src/app.css`, `src/lib/i18n/locales/pt-BR.json`, `src/lib/ui/{PrintableWorksheetDoc,AnswerKeyDoc,WorksheetGradeForm,index,components.spec}.*`, `src/routes/{+layout,+page,page.spec,worksheets/+page,worksheets/grade/+page}.*`.
- **Qualidade & E2E**: `scripts/check-no-mocks-in-build.js`, `e2e/smoke.spec.ts`.

---

## 4. Verificação

- **`pnpm verify`**: **10/10 passos verdes** (`svelte-check` 0 erros/0 avisos, `prettier` + `eslint` limpos, `check-no-hardcoded-colors` 0 cores hardcoded em 20 componentes `.svelte`, Vitest **22/22**, `vite build` produção, `check-no-mocks-in-build` 0 mocks, `check-migrations` validando `0003_worksheets.sql` com `0001` e `0002` intactas, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` **41/41**).
- **`pnpm test:e2e` (Playwright)**: **2/2 verdes** (11,4s; incluindo PDF A4 real em `@media print` com exatamente 2 páginas para 2 folhas e 1 página para o gabarito separado; zero erros de página e zero requisições externas).

### Validação em `pnpm tauri dev` e Impressão (Seção 8 — Registro Transparente)
- **Verificado pelo agente em `pnpm tauri dev`**: boot completo do executável desktop `degrau-app.exe` sobre `%APPDATA%\com.degrau.desktop\degrau.db` aplicando a migração `0003_worksheets.sql` sem erros (`Degrau inicializado com sucesso version=0.1.0`), e renderização real em PDF A4 via Chromium (`page.emulateMedia({ media: "print" })` + `page.pdf({ format: "A4" })`) comprovando exatamente 2 páginas para 2 folhas de treino (20 questões/página, 2 colunas, P&B, margens de 15 mm, sem cabeçalho de navegação da app e sem gabarito no DOM) e 1 página para o gabarito separado.
- **Limitação observada do ambiente automatizado (não fabricada)**: o terminal do agente executa em sessão não interativa sem controle de GUI do diálogo nativo de impressão do Windows; portanto, o clique interativo em `window.print()` → **"Salvar como PDF"** dentro do WebView2 e a impressão em impressora física / papel real ficam para validação direta do **Diretor** no desktop (caso o WebView2 apresente qualquer comportamento inesperado no diálogo de impressão, será tratado imediatamente com ADR antes de adicionar qualquer dependência).

### Matriz de Cobertura — Testes Exigidos (Seção 7 da Fase 5)

| Teste exigido (Seção 7) | Teste que o cobre | Arquivo |
|---|---|---|
| Rust: criação de `1..=5` folhas; `count` `0` e `6` ⇒ erro sem gravar | `creation_validation_short_code_snapshot_immutability_and_dto_safety` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: etapa inválida e aluno arquivado/inexistente ⇒ erro sem gravar | `creation_validation_short_code_snapshot_immutability_and_dto_safety` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: `short_code` sequencial/único (`F-0001`, `F-0002`...) e formato `>4` dígitos (`F-10000`) | `creation_validation_short_code_snapshot_immutability_and_dto_safety` e `contract_worksheet_store` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs`, `crates/core/src/testing.rs` |
| Rust: SNAPSHOT — alterar coluna `seed` no banco mantém `get_worksheet_for_print` idêntico | `creation_validation_short_code_snapshot_immutability_and_dto_safety` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: DTO de impressão JSON sem `"answer"`, `"expected_display"`, `"error_tags"` nem valor de resposta | `creation_validation_short_code_snapshot_immutability_and_dto_safety` e `all_registered_commands_have_valid_json_fixtures` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs`, `src-tauri/src/contracts.rs` |
| Rust: `get_answer_key` confere com `check_answer` para todos os itens (inclusive resto) | `creation_validation_short_code_snapshot_immutability_and_dto_safety` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: correção modo `answers` (`18/20` ⇒ `Advance`; `17/20`, `16/20` ⇒ `Repeat`; `15/20` ⇒ `Regress`; tempo acima da meta ⇒ `Repeat`; meta apertada; resposta vazia = errada) e modo `marks` equivalente | `grade_answers_marks_thresholds_tightened_progress_applied_and_validation_errors` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: erros na correção sem gravar (`19` itens, posição duplicada, `total_seconds` `0` e `7201`, `tz` fora da faixa, já `graded`, outro aluno, inexistente) | `grade_answers_marks_thresholds_tightened_progress_applied_and_validation_errors` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: `progress_applied = false` quando etapa da folha difere da atual (`block_result` e `attempts` gravados, `student_progress` intacto) e aluno sem progresso prévio | `grade_answers_marks_thresholds_tightened_progress_applied_and_validation_errors` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: `session` com `origin = "mixed"` (tela + papel) e `get_daily_plan` / `streak` contando blocos de papel | `mixed_session_and_daily_plan_streak_count_paper_blocks` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: rollback total com falha injetada (folha continua `pending`, nada gravado) | `rollback_on_injected_failure_keeps_worksheet_pending_and_writes_nothing` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: folha de nivelamento (4 × etapas por trilha, ordem, cenários tudo certo / falha 3ª / falha 1ª / mistura, `placed_by_placement = true`, zero `block_result`/`attempt`) | `placement_worksheet_all_tracks_and_scenarios_without_block_results` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: persistência após fechar e reabrir arquivo SQLite | `worksheet_persistence_survives_closing_and_reopening_sqlite_file` | `crates/store-sqlite/tests/phase5_paper_mode_tests.rs` |
| Rust: contrato do `WorksheetStore` em `run_store_contract_suite` | `contract_worksheet_store` (via `sqlite_passes_generic_store_contract_suite`) | `crates/core/src/testing.rs`, `crates/store-sqlite/src/lib.rs` |
| Contratos JSON: 25 fixtures versionadas validadas em Rust e TS | `all_registered_commands_have_valid_json_fixtures` e `contracts.spec.ts` | `src-tauri/src/contracts.rs`, `src/lib/data/contracts.spec.ts` |
| Vitest: componente de folha impressa (20/pág, 2 colunas, paginação placement, cabeçalho completo, zero respostas no DOM, `"= ____ r ____"`) | `PrintableWorksheetDoc renderiza 20 questões em 2 colunas...` e `PrintableWorksheetDoc pagina folha de nivelamento de 36 questões...` | `src/lib/ui/components.spec.ts` |
| Vitest: tela de correção (Enter, atalhos `c`/`e`, botão desabilitado até completar, Dialog) | `WorksheetGradeForm navega com Enter, usa atalhos c/e, desabilita envio até completar e abre Dialog` | `src/lib/ui/components.spec.ts` |
| Vitest: tela de gabarito | `AnswerKeyDoc exibe código, etapas agrupadas de 4 em 4 no placement e respostas numeradas` | `src/lib/ui/components.spec.ts` |
| Playwright E2E: gerar 2 folhas → prévia 2 códigos → PDF A4 com 2 páginas sem respostas no DOM → reimpressão idêntica → gabarito separado (PDF 1 pág.) → corrigir nos 2 modos → nivelamento no papel → zero reqs externas e zero erros | `gera 2 folhas A4 (PDF com 2 páginas sem respostas no DOM), reimprime idêntico, gera gabarito separado, corrige nos 2 modos e conclui nivelamento no papel sem requisições externas` | `e2e/smoke.spec.ts` |

---

## 5. Como Testar

```bash
git checkout fase-5-modo-papel
pnpm install
pnpm verify
pnpm test:e2e
pnpm tauri dev
```

No `pnpm tauri dev`:
1. Na Home, clique em **Gerar folhas**, escolha trilha, etapa e `2` folhas e clique em **Gerar e imprimir**.
2. Na prévia, clique em **Imprimir**, selecione **Salvar como PDF** no diálogo do Windows e verifique no PDF gerado: formato A4, margens de 15 mm, 2 colunas (1..10 e 11..20), exatamente 1 página por folha e somente preto e branco.
3. Volte à lista, teste **Reimprimir** (idêntica) e **Imprimir gabarito** (documento separado).
4. Clique em **Corrigir**, teste os modos **Digitar respostas** (`Enter`/`Tab`) e **Marcar certo/errado** (`c`/`e`), informe o tempo total e confirme a correção.
5. Na Home, em **Ponto de partida**, clique em **No papel** em uma trilha para gerar, imprimir e corrigir a folha fixa de nivelamento.

---

## 6. Pendências e Riscos

- Validação interativa do diálogo `window.print()` → "Salvar como PDF" no WebView2 e impressão em impressora física aguardando teste do Diretor no desktop real.
- Nenhuma pendência técnica bloqueante na Fase 5. Painel dos pais, PIN Argon2id e backup seguem para a Fase 6.

---

## 7. Fechamento

- Tag criada: `v0.6.0-fase5`.
- DoD (4 níveis) conferido:
  - Nível 1 (Banco): `0001_init.sql` e `0002_progress_and_blocks.sql` intactas; `0003_worksheets.sql` aditiva sem recriação; único parcial em `short_code`; correção em transação única com rollback provado; `WorksheetStore` coberta na suíte de contrato; zero PII em logs.
  - Nível 2 (Core): `crates/core` sem Tauri e sem `sqlx`; snapshot imutável, correção e nivelamento fixo 100% no core; sem `unwrap`/`expect`/`panic!` em produção.
  - Nível 3 (IPC): 25 comandos registrados e tipados; 25 fixtures JSON validadas por `cargo test` e Vitest; `capabilities/default.json` estritamente `["core:default"]`; zero chamadas de rede.
  - Nível 4 (UI): zero cores hardcoded (20 componentes `.svelte`); 100% `svelte-i18n` (`pt-BR`); contraste AA, foco visível, `@media print` A4 P&B validado em PDF real via Playwright; zero mocks no build de produção; Vitest 22/22, Playwright E2E 2/2 e `pnpm verify` 10/10 verdes.
