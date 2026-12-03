# Relatório da Fase 4 — Alunos, Nivelamento na Tela e Sessão Diária

**Branch:** `fase-4-alunos-sessao`
**Base:** `main` (`42af94f` / `v0.4.0-fase3`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Todas as entregas previstas na Fase 4 (`docs/05-roadmap.md`) foram implementadas dentro do escopo estrito (sem folhas de papel, sem painel dos pais, sem backup, sem nova migração SQLite, sem novas dependências e com `capabilities/default.json` estritamente em `["core:default"]`):

- **Documentação atualizada** (conforme autorizado, sem alterar valores existentes):
  - `docs/02-modelo-dados.md`: documentado o uso de `session` (um registro por aluno e dia local; `ended_at` atualizado para o último bloco do dia) e das chaves `current_student_id` e `daily_block_count` em `setting`.
  - `docs/03-regras-negocio.md`: adicionada a seção `13. Alunos, Nivelamento na Tela e Sessão Diária`.
- **Gestão completa de alunos (`crates/core/src/services/students.rs`)**:
  - Validação no core: nome com `trim()`, `1..=40` caracteres, sem caracteres de controle, unicidade case-insensitive (inclusive Unicode) entre ativos e `birth_year` opcional em `2000..=2100`.
  - `create_student`, `update_student`, `archive_student` (soft-delete preservando progresso e histórico, sem restauração pela UI), `list_students`, `get_current_student` (limpa `current_student_id` em `setting` se o aluno foi arquivado ou não existe) e `set_current_student`.
- **Nivelamento adaptativo na tela (`crates/core/src/services/placement.rs`)**:
  - Reutiliza `AdaptivePlacement` e `engine::generate_block(etapa, seed, 15)` via `SeedSource`.
  - `start_placement`, `placement_answer` e `abort_placement`, com teto de 8 nivelamentos pendentes em memória (descartando o mais antigo).
  - DTO `PlacementStep::InProgress` nunca expõe etapa, gabarito nem `error_tags`; respostas vazias/puladas contam como erradas; tempo não é medido; ao finalizar, grava `student_progress` via `ProgressState::from_placement` (`placed_by_placement = true`, `consecutive_approvals = 0`, `time_goal_tightened = false`) em transação única, sem criar `block_result` nem `attempt`.
- **Sessão diária, relógio injetável e sequência (`crates/core/src/services/clock.rs` e `daily.rs`)**:
  - Trait `Clock` (`SystemClock` / `FixedClock`) injetada no `CoreServices`.
  - Dia local em `i64`: `(unix_segundos + tz_offset_minutes * 60).div_euclid(86400)`, validando `tz_offset_minutes` em `-840..=840`.
  - `start_block` atualizado para receber `tz_offset_minutes`; `submit_block` faz get-or-create da `session` do `(aluno, dia local)` (`origin = screen`), grava `block_result.session_id` e atualiza `session.ended_at` dentro da mesma transação atômica.
  - `daily_block_count` (`2` ou `3`, padrão `3`) e `get_daily_plan` calculando `completed_blocks`, `session_completed`, `next_track` (menor etapa → prática mais antiga / nunca praticada primeiro → ordem fixa; sem repetir a última trilha de hoje com 2+ elegíveis; excluindo trilhas concluídas) e `streak_days` (hoje ou ontem mantendo viva; sem punição visual).
- **SQLite (`crates/store-sqlite`)**: `SessionStore` implementada sobre a tabela `session` já existente em `0002_progress_and_blocks.sql`, `BlockStore::list_all_by_student`, `active = 0` no `soft_delete` de aluno e extensão da `run_store_contract_suite` com `contract_session_store`. Zero novas migrações.
- **IPC Tauri e contratos (`src-tauri`)**: 17 comandos registrados (9 novos + `start_block` atualizado) e 17 fixtures JSON versionadas validadas tanto em `cargo test` quanto em Vitest (`contracts.spec.ts`).
- **Frontend (`src/`)**:
  - Ports e adaptadores Tauri `StudentRepository` (estendido), `PlacementRepository`, `DailyRepository` e `BlockRepository` (atualizado com `tz_offset_minutes`), com mocks determinísticos isolados exclusivamente em `import.meta.env.DEV` (validados pelo gate `check-no-mocks-in-build.js`).
  - Nova Home (`src/routes/+page.svelte`) substituindo a provisória: boas-vindas sem aluno, barra de aluno atual (`StudentSelectorBar`) com troca/criação/edição/arquivamento com confirmação, convite ao nivelamento quando sem progresso, cartão "Sessão de hoje" (`SessionCard`) com bolinhas `n/planejados`, streak, seletor `2`/`3`, "Começar"/"Continuar" e "Mais um bloco", seção "Treino livre" (4 trilhas) e seção "Ponto de partida" ("Descobrir"/"Refazer" com diálogo de confirmação quando já existe progresso).
  - Tela de Nivelamento (`src/routes/placement/+page.svelte`): 1 pergunta grande por tela, sem barra `n/20`, sem cronômetro, sem feedback por pergunta, Enter + `NumericKeypad`, "Pular", `Escape` com diálogo de confirmação + `abort_placement`, resultado "Vamos começar por aqui: `<etapa>`" e suporte ao fluxo sequencial das 4 trilhas podendo parar a qualquer momento.
  - Tela de Bloco (`src/routes/block/+page.svelte`): integrada à sessão diária ("Próximo bloco" leva ao `next_track` da sessão; último bloco exibe celebração da sessão concluída com streak e opção "Mais um bloco") e mensagens positivas calmas por situação em `src/lib/messages.ts` + `pt-BR.json`.

---

## 2. Decisões e ADRs

- **Nenhum ADR novo necessário**: zero dependências externas adicionadas no Rust ou no frontend; zero migrações novas (tabelas `student`, `setting`, `session`, `block_result` e `student_progress` existentes atenderam 100% dos requisitos); `capabilities/default.json` segue estritamente em `["core:default"]`.
- **Resolução de `(aluno, dia local)` no core em Rust puro**: em vez de alterar o schema de `session` para adicionar coluna `local_day`, `get_or_create_daily_session` e `get_daily_plan` leem os registros ativos do aluno e convertem `started_at`/`created_at` (RFC3339 UTC) com `(unix + tz_offset_minutes * 60).div_euclid(86400)`. Isso preserva o congelamento de migrações e garante comportamento idêntico para qualquer fuso `-840..=840` (inclusive troca de fuso pelo usuário).

---

## 3. Alterações Principais

- **Docs**: `docs/02-modelo-dados.md`, `docs/03-regras-negocio.md` (seção 13).
- **Core**: `crates/core/src/{domain/mod,store/mod,testing,lib}.rs`, `crates/core/src/services/{mod,clock,students,placement,daily,block}.rs`.
- **SQLite**: `crates/store-sqlite/src/lib.rs`, `crates/store-sqlite/tests/phase3_screen_mode_tests.rs`, `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs`.
- **Tauri**: `src-tauri/src/{lib,contracts}.rs`, `src-tauri/src/commands/{mod,students,blocks,placement,daily}.rs`.
- **Frontend Data & Fixtures**: `src/lib/data/{types,index,student-repository,tauri-student-repository,mock-student-repository,block-repository,tauri-block-repository,mock-block-repository,placement-repository,tauri-placement-repository,mock-placement-repository,daily-repository,tauri-daily-repository,mock-daily-repository,mock-backend,contracts.spec}.ts` e 10 arquivos de fixture em `src/lib/data/fixtures/contracts/` (9 novos + `start_block.json` atualizado).
- **Frontend UI & Rotas**: `src/lib/messages.ts`, `src/lib/messages.spec.ts`, `src/lib/i18n/locales/pt-BR.json`, `src/lib/ui/{SessionCard,StudentSelectorBar,index,components.spec}.*`, `src/routes/{+page,page.spec,block/+page,placement/+page}.*`.
- **Qualidade & E2E**: `scripts/check-no-mocks-in-build.js`, `e2e/smoke.spec.ts`.

---

## 4. Verificação

- **`pnpm verify`**: **10/10 passos verdes** (`svelte-check` 0 erros/0 avisos, `prettier` + `eslint` limpos, `check-no-hardcoded-colors` 0 cores hardcoded em 15 componentes `.svelte`, Vitest **17/17**, `vite build` produção, `check-no-mocks-in-build` 0 mocks, `check-migrations` 0001 e 0002 intactas sem novas migrações, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` **35/35**).
- **`pnpm test:e2e` (Playwright)**: **1/1 verde** (3,4s; zero erros de página e zero requisições externas).

### Matriz de Cobertura — Testes Exigidos (Seção 6 da Fase 4)

| Teste exigido (Seção 6) | Teste que o cobre | Arquivo |
|---|---|---|
| Rust: alunos — validações de nome (vazio, trim, 40 chars, caracteres de controle) | `students_validation_case_insensitive_uniqueness_archive_and_current_student` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: alunos — duplicado sem diferenciar caixa (ASCII e Unicode, create e update) | `students_validation_case_insensitive_uniqueness_archive_and_current_student` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: alunos — `birth_year` (`2000..=2100`, inválido rejeitado) | `students_validation_case_insensitive_uniqueness_archive_and_current_student` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: alunos — `archive_student` (soft-delete preserva progresso) e `current_student` limpo ao arquivar/inexistente | `students_validation_case_insensitive_uniqueness_archive_and_current_student` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: nivelamento — perfeito até etapa 3 + 2 erros seguidos ⇒ `placed 02` | `placement_scenarios_persistence_overwrite_validation_dto_safety_and_abort` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: nivelamento — falha logo na `01` (vazia/pulada) ⇒ `placed 01` | `placement_scenarios_persistence_overwrite_validation_dto_safety_and_abort` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: nivelamento — teto de 15 questões na mesma etapa | `placement_scenarios_persistence_overwrite_validation_dto_safety_and_abort` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: nivelamento — dominar todas as etapas da trilha | `placement_scenarios_persistence_overwrite_validation_dto_safety_and_abort` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: nivelamento — persistência com `placed_by_placement = true` (zero `block_result`) e sobrescrita | `placement_scenarios_persistence_overwrite_validation_dto_safety_and_abort` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: nivelamento — `placement_id` inválido, resposta após fim, aluno inválido, teto de 8, `abort` e DTO sem resposta/etapa/tags | `placement_scenarios_persistence_overwrite_validation_dto_safety_and_abort` e `all_registered_commands_have_valid_json_fixtures` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs`, `src-tauri/src/contracts.rs` |
| Rust: dia local — offsets `-180`, `0`, `+840`, viradas exatas e sinal do offset | `local_day_offsets_boundaries_and_sign_validation` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: streak — vários blocos no mesmo dia, sequência de 3 dias, buraco quebra, ontem mantém viva, hoje conta, zero | `streak_daily_session_and_daily_block_count_rules` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: `next_track` — menor etapa, desempate por prática mais antiga/nunca praticada, ordem fixa, sem repetir trilha consecutiva com 2+ elegíveis, única elegível, nenhuma, `track_completed` excluída | `next_track_selection_tie_breaks_no_consecutive_repeat_and_completed_exclusion` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: sessão — get-or-create idempotente por aluno/dia, `session_id` em `block_result`, `ended_at` atualizado, 2 dias geram 2 sessões, `tz` fora da faixa ⇒ erro | `streak_daily_session_and_daily_block_count_rules` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: `daily_block_count` (`2`, `3`, inválido) | `streak_daily_session_and_daily_block_count_rules` | `crates/store-sqlite/tests/phase4_students_placement_daily_tests.rs` |
| Rust: extensão de `run_store_contract_suite` para `SessionStore` | `contract_session_store` (via `sqlite_passes_generic_store_contract_suite`) | `crates/core/src/testing.rs`, `crates/store-sqlite/src/lib.rs` |
| Contratos JSON: 17 fixtures versionadas validadas em Rust e TS | `all_registered_commands_have_valid_json_fixtures` e `contracts.spec.ts` | `src-tauri/src/contracts.rs`, `src/lib/data/contracts.spec.ts` |
| Vitest: componentes novos (`SessionCard`, `StudentSelectorBar`, nova Home) | `components.spec.ts` e `page.spec.ts` | `src/lib/ui/components.spec.ts`, `src/routes/page.spec.ts` |
| Vitest: mensagens positivas por situação (bloco, trilha concluída, sessão concluída, marcos 3/7/14/30) | `messages.spec.ts` | `src/lib/messages.spec.ts` |
| Playwright E2E: criar aluno → nivelamento de 1 trilha → sessão de 3 blocos pelo teclado → streak 1 e sessão concluída → "Mais um bloco" → trocar de aluno; zero reqs externas; zero erros | `cria aluno, faz nivelamento de uma trilha, conclui sessão de 3 blocos pelo teclado, faz Mais um bloco e troca de aluno sem requisições externas` | `e2e/smoke.spec.ts` |

---

## 5. Como Testar

```bash
git checkout fase-4-alunos-sessao
pnpm install
pnpm verify
pnpm test:e2e
pnpm tauri dev
```

No `pnpm tauri dev`:
1. Na tela de boas-vindas, clique em **Criar aluno** e crie um perfil (ex.: `Lucas`).
2. Clique em **Descobrir ponto de partida** (ou em **Descobrir** em Soma) para experimentar o nivelamento adaptativo na tela (sem cronômetro, sem barra `n/20`, com `Escape` abrindo confirmação).
3. De volta à Home, use o cartão **Sessão de hoje**: alterne entre `2` e `3` blocos, clique em **Começar** e conclua os blocos da sessão pelo teclado (`Enter`), conferindo a celebração de sessão concluída com sequência e o botão **Mais um bloco**.
4. Crie um segundo aluno, troque no seletor, edite o nome e teste arquivar com confirmação.

---

## 6. Pendências e Riscos

- **Nenhuma pendência técnica bloqueante** na Fase 4.
- Modos fora de escopo (folhas de papel/PDF, painel dos pais com PIN Argon2id e backup) seguem planejados para as Fases 5 e 6.

---

## 7. Fechamento

- Tag criada: `v0.5.0-fase4`.
- DoD (4 níveis) conferido:
  - Nível 1 (Banco): `0001_init.sql` e `0002_progress_and_blocks.sql` intactas (zero novas migrações); `session` + `block_result` + 20 `attempt`s + `student_progress` em transação única; `SessionStore` coberta na suíte de contrato; zero PII em logs.
  - Nível 2 (Core): `crates/core` sem Tauri e sem `sqlx`; `Clock` injetável; `PlacementService`, `DailyService` e validação completa de alunos 100% no core; sem `unwrap`/`expect`/`panic!` em produção.
  - Nível 3 (IPC): 17 comandos registrados e tipados; 17 fixtures JSON validadas por `cargo test` e Vitest; `capabilities/default.json` estritamente `["core:default"]`; zero chamadas de rede.
  - Nível 4 (UI): zero cores hardcoded (15 componentes `.svelte`); 100% `svelte-i18n` (`pt-BR`); contraste AA, foco visível, `prefers-reduced-motion`; zero mocks no build de produção; Vitest 17/17, Playwright E2E verde e `pnpm verify` 10/10 verde.
