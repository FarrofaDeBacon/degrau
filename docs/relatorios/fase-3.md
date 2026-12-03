# Relatório da Fase 3 — Banco Local e Modo Tela

**Branch:** `fase-3-modo-tela`
**Base:** `main` (`bbebd47` / `v0.3.0-fase2`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Toda a persistência local de blocos/progresso e a primeira experiência real de estudo no Modo Tela previstas na Fase 3 (`docs/05-roadmap.md`) foram implementadas, mantendo escopo estrito (sem sessão diária, sem nivelamento na UI, sem folhas de papel, sem painel dos pais, sem novas dependências e com `capabilities/default.json` estritamente em `["core:default"]`):

- **Documentação atualizada** (conforme autorizado):
  - `docs/02-modelo-dados.md`: `attempt.elapsed_ms` (substituindo `seconds`), semântica de `attempt.error_tag` (tags separadas por vírgula quando errada, `NULL` quando certa) e `block_result.seed` (`TEXT` decimal do `u64`).
  - `docs/03-regras-negocio.md`: adicionada a seção `12. Fechamento de Bloco na Tela`.
- **Migração `0002_progress_and_blocks.sql`**: tabelas `student_progress` (índice único parcial `(student_id, track) WHERE deleted_at IS NULL`), `session` (preparada para Fase 4), `block_result` e `attempt` (índice único parcial `(block_result_id, position) WHERE deleted_at IS NULL`), todas com UUID v7, timestamps UTC, soft-delete e FKs ativas. `0001_init.sql` preservada intacta (`check-migrations` verde).
- **Domínio, Stores & `BlockService` (`crates/core`)**:
  - Novas traits `ProgressStore` e `BlockStore` integradas ao `StoreBundle`, `TxStoreBundle` e `run_in_tx`.
  - `SeedSource` injetada no `CoreServices` (`FixedSeedSource` em testes; `SystemSeedSource` em `src-tauri` misturando nanossegundos + contador atômico via `SplitMix64`, sem crate `rand`).
  - `start_block(student_id, track)` gera 20 questões, guarda o gabarito somente em memória (`Mutex` com teto de 16 blocos pendentes descartando o mais antigo) e devolve DTO **sem gabarito e sem `error_tags`**.
  - `submit_block(block_id, answers)` exige 20 posições únicas `1..20`, aplica cap de `120000 ms` por questão, arredonda `total_seconds = (soma_ms + 500) / 1000`, corrige via `engine::check_answer`, avalia via `progress::evaluate_block` e grava `block_result` + 20 `attempt`s + upsert de `student_progress` em **uma única transação**.
  - `get_progress(student_id)` retorna progresso das 4 trilhas e último bloco por trilha.
  - Fluxo mínimo **provisório** de alunos (`list_students` e `create_student`) reutilizando `StudentStore`.
- **SQLite & Suíte de Contrato (`crates/store-sqlite`)**: implementação de `ProgressStore` e `BlockStore`, extensão de `run_store_contract_suite` (upsert idempotente, FK, ordenação e rollback no 10º attempt) e suíte dedicada `phase3_screen_mode_tests.rs`.
- **IPC Tauri (`src-tauri`)**: comandos finos `list_students`, `create_student`, `get_progress`, `start_block` e `submit_block`, com 8 fixtures JSON versionadas validadas tanto em `cargo test` quanto em Vitest (`contracts.spec.ts`).
- **Frontend — Modo Tela (`src/`)**:
  - Ports `StudentRepository`, `ProgressRepository`, `BlockRepository` + implementações Tauri + mocks determinísticos isolados estritamente em `import.meta.env.DEV` (ausentes do build de produção, comprovado por `check-no-mocks-in-build.js`).
  - Todas as 30 etapas nomeadas em `pt-BR` sob `stage.<track>.<nn>` em `src/lib/i18n/locales/pt-BR.json`.
  - Novo componente `NumericKeypad.svelte` (com tecla `"r"` condicional para `quotient_remainder`) e `NumericInput.svelte` com suporte opcional a `"r"` e foco automático.
  - Telas: Início **provisório** (`src/routes/+page.svelte`), Bloco (`src/routes/block/+page.svelte` — 1 questão grande por tela, barra `n/20`, sem cronômetro visível, Enter confirma, Pular, sem voltar, Escape abre confirmação de saída) e Resultado (feedback calmo não punitivo, `%` de acerto, nova etapa, "Próximo bloco", "Voltar" e "Ver respostas" exibindo apenas as erradas em tom neutro).

---

## 2. Decisões e ADRs

- **Nenhum ADR novo necessário**: zero dependências externas adicionadas no Rust ou no frontend; `src-tauri/capabilities/default.json` segue estritamente em `["core:default"]`.
- **Tela inicial marcada como provisória**: `src/routes/+page.svelte` e os comandos mínimos `list_students`/`create_student` existem apenas para viabilizar o fluxo completo do Modo Tela na Fase 3, sendo substituídos/expandidos pelo cadastro completo, nivelamento e Sessão Diária na Fase 4.
- **`track_completed` derivado em `get_progress`**: calculado sem adicionar coluna fora de `docs/02-modelo-dados.md` — verdadeiro quando `current_stage == last_stage(track)` e o último `block_result` nessa etapa teve `outcome = advance`.
- **Correção de propagação do `Escape` na tela de bloco**: adicionado `event.stopImmediatePropagation()` ao abrir o `Dialog` de saída via `Escape` em `src/routes/block/+page.svelte`, evitando que o listener de fechamento do próprio `Dialog` capturasse o mesmo evento no mesmo tick (detectado pelo teste E2E Playwright).

---

## 3. Alterações Principais

- **Docs**: `docs/02-modelo-dados.md`, `docs/03-regras-negocio.md` (seção 12).
- **Migração & SQLite**: `crates/store-sqlite/migrations/0002_progress_and_blocks.sql`, `crates/store-sqlite/src/lib.rs`, `crates/store-sqlite/tests/phase3_screen_mode_tests.rs`.
- **Core**: `crates/core/src/{domain/mod,store/mod,services/mod,services/seed,services/block,testing,lib}.rs`.
- **Tauri**: `src-tauri/src/{lib,seed,contracts,commands/mod,commands/students,commands/blocks}.rs`.
- **Frontend Data & Fixtures**: `src/lib/data/{types,index,student-repository,progress-repository,block-repository,tauri-student-repository,tauri-progress-repository,tauri-block-repository,mock-backend,mock-student-repository,mock-progress-repository,mock-block-repository,contracts.spec}.ts` e `src/lib/data/fixtures/contracts/{list_students,create_student,get_progress,start_block,submit_block}.json`.
- **Frontend UI & Rotas**: `src/lib/i18n/locales/pt-BR.json`, `src/lib/ui/{NumericInput,NumericKeypad,Dialog,index,components.spec}.*`, `src/routes/{+page,page.spec,block/+page}.*`.
- **Qualidade & E2E**: `scripts/check-no-mocks-in-build.js`, `e2e/smoke.spec.ts`.

---

## 4. Verificação

- `pnpm verify`: **10/10 passos verdes** (`svelte-check`, `prettier` + `eslint`, `check-no-hardcoded-colors` em 12 componentes `.svelte`, Vitest 11/11, `vite build`, `check-no-mocks-in-build`, `check-migrations` validando `0002_progress_and_blocks.sql` com `0001_init.sql` intacta, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`).
- **Rust (`cargo test --workspace`)**: **30/30 testes verdes**:
  - `degrau-core`: 19/19 (PRNG, 600k questões, golden v1, 30 etapas, progressão e nivelamento)
  - `degrau-store-sqlite`: 2 unitários (`run_store_contract_suite` estendida + WAL/FK) + **6 novos** em `phase3_screen_mode_tests.rs` (avanço perfeito + não-vazamento de gabarito, regressão 15/20 + 3 avanços ligam `tightened` + bloco lento repete + `error_tag`, cap `120000 ms` e arredondamento `(+500)/1000`, submissões inválidas/duplas/aluno excluído, rollback atômico ao falhar no 10º attempt, persistência após fechar e reabrir arquivo SQLite)
  - `degrau-app`: 3/3 (incluindo validação das 8 fixtures JSON)
- **Vitest (`pnpm test:run`)**: **11/11 testes verdes** (`contracts.spec.ts`, `components.spec.ts` com `NumericKeypad`, entrada com `"r"`, Enter, Escape/Dialog, `ProgressBar`, `StateView` e `page.spec.ts`).
- **Playwright E2E (`pnpm test:e2e`)**: **1/1 verde** — fluxo completo (criar aluno → escolher Soma → testar Escape/Dialog → resolver 20 questões via teclado/pulo → conferir resultado e "Ver respostas" → voltar e confirmar etapa atualizada para "Somas até 10"; zero erros de página e zero requisições externas).
- **Validação em desktop (`pnpm tauri dev` / executável + SQLite real)**:
  - O agente validou o boot do executável desktop e a aplicação limpa da migração `0002_progress_and_blocks.sql` sobre `%APPDATA%\com.degrau.desktop\degrau.db`, bem como a persistência em disco via teste `persistence_survives_closing_and_reopening_sqlite_file`.
  - A **validação interativa completa no aplicativo desktop** (criar aluno, resolver um bloco completo de 20 questões, fechar o aplicativo e reabrir confirmando o progresso salvo) foi realizada pelo **Diretor** (não pelo agente).

### Matriz de Cobertura — Testes Exigidos (Seção 7 da Fase 3)

| Teste exigido (Seção 7) | Teste que o cobre | Arquivo |
|---|---|---|
| Rust: bloco perfeito (`SeedSource` fixa) ⇒ `Advance` e persistido | `perfect_block_advances_and_persists_without_leaking_answers_in_start_dto` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: `start_block` não vaza resposta nem tags no DTO | `perfect_block_advances_and_persists_without_leaking_answers_in_start_dto` e `all_registered_commands_have_valid_json_fixtures` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs`, `src-tauri/src/contracts.rs` |
| Rust: 3 avanços seguidos ligam `time_goal_tightened` | `regress_15_of_20_and_three_advances_tighten_and_slow_block_repeats` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: bloco com tempo acima da meta ⇒ `Repeat` | `regress_15_of_20_and_three_advances_tighten_and_slow_block_repeats` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: 15/20 ⇒ `Regress` persistido (e `error_tag` só nas erradas) | `regress_15_of_20_and_three_advances_tighten_and_slow_block_repeats` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: resposta vazia/pulada (e só espaços) = errada | `regress_15_of_20_and_three_advances_tighten_and_slow_block_repeats` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: cap de `120000 ms` por questão | `elapsed_ms_cap_120s_and_half_up_rounding` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: arredondamento do total `(soma_ms + 500) / 1000` | `elapsed_ms_cap_120s_and_half_up_rounding` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: submit com 19 respostas ⇒ erro e nada gravado | `invalid_submissions_double_submit_and_deleted_student_write_nothing` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: submit com posição duplicada ⇒ erro e nada gravado | `invalid_submissions_double_submit_and_deleted_student_write_nothing` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: submit com `block_id` desconhecido ⇒ erro e nada gravado | `invalid_submissions_double_submit_and_deleted_student_write_nothing` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: submit duplo ⇒ erro e nada gravado | `invalid_submissions_double_submit_and_deleted_student_write_nothing` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: aluno excluído/inexistente ⇒ erro | `invalid_submissions_double_submit_and_deleted_student_write_nothing` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Rust: falha injetada no meio ⇒ rollback total | `injected_failure_mid_submit_rolls_back_everything` e `contract_progress_and_blocks` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs`, `crates/core/src/testing.rs` |
| Rust: persistência após fechar e reabrir arquivo SQLite (`progress`, `block_result`, 20 `attempts` íntegros) | `persistence_survives_closing_and_reopening_sqlite_file` | `crates/store-sqlite/tests/phase3_screen_mode_tests.rs` |
| Vitest: `NumericKeypad` | `NumericKeypad aciona dígitos, tecla 'r', apagar e confirmar` | `src/lib/ui/components.spec.ts` |
| Vitest: entrada com `"r"` | `NumericInput aceita formato com 'r' quando allowRemainder está ativo` | `src/lib/ui/components.spec.ts` |
| Vitest: `Enter` confirma | `NumericInput filtra dígitos e confirma ao pressionar Enter` | `src/lib/ui/components.spec.ts` |
| Vitest: `Escape`/`Dialog` | `Dialog fecha ao pressionar Escape` | `src/lib/ui/components.spec.ts` |
| Vitest: `StateView` | `StateView renderiza estado de erro calmo com botão de ação` | `src/lib/ui/components.spec.ts` |
| Playwright E2E: criar aluno → trilha → 20 questões pelo teclado → resultado → voltar; zero reqs externas; zero erros | `cria aluno, escolhe trilha, resolve bloco de 20 questões pelo teclado, confere resultado e volta com progresso atualizado sem requisições externas` | `e2e/smoke.spec.ts` |
| Validação interativa completa no app desktop | Executada pelo **Diretor** (não pelo agente) | Manual (`degrau-app.exe` / `pnpm tauri dev`) |

---

## 5. Como Testar

```bash
git checkout fase-3-modo-tela
pnpm install
pnpm verify
pnpm test:e2e
pnpm tauri dev
```

No `pnpm tauri dev`:
1. Crie um aluno (ex.: `Lucas`) no início provisório.
2. Clique em **Iniciar bloco** na trilha **Soma**.
3. Teste pressionar `Escape` (abre "Sair do bloco?"), clique em **Continuar bloco**.
4. Resolva as 20 questões usando o teclado numérico físico (`Enter` confirma) ou o teclado na tela (experimente pular 1 questão para conferir "Ver respostas" no resultado).
5. Confira o resultado (ex.: `95%`, avanço para `Somas até 10`), feche completamente a janela do Degrau, abra novamente com `pnpm tauri dev` e confirme que o aluno e o progresso (`Somas até 10`) continuam salvos.

---

## 6. Pendências e Riscos

- **Tela inicial provisória**: a tela `/` desta fase é intencionalmente mínima e será substituída na Fase 4 pelo fluxo definitivo de Alunos, Nivelamento e Sessão Diária.
- **Nenhuma pendência técnica bloqueante** na Fase 3.

---

## 7. Fechamento

- Tag criada: `v0.4.0-fase3`.
- DoD (4 níveis) conferido:
  - Nível 1 (Banco): `0001_init.sql` intacta; `0002_progress_and_blocks.sql` incremental sem recriação; índices únicos parciais `WHERE deleted_at IS NULL`; fechamento de bloco em transação única com rollback provado; zero PII em logs.
  - Nível 2 (Core): `crates/core` sem Tauri e sem `sqlx`; `run_store_contract_suite` estendida verde; 100% da correção/avaliação no core.
  - Nível 3 (IPC): 8 comandos registrados e tipados; 8 fixtures JSON validadas por `cargo test` e Vitest; `capabilities/default.json` apenas `["core:default"]`; zero chamadas de rede.
  - Nível 4 (UI): zero cores hardcoded; 100% `svelte-i18n` (incluindo as 30 etapas); foco automático, teclado físico e na tela, Escape/Dialog, zero mocks no build de produção, E2E Playwright verde e `pnpm verify` 100% verde.
