# Relatório da Fase 9 — Fundação para Novas Trilhas + Múltiplos e Divisores

**Branch:** `fase-9-novas-trilhas`  
**Base:** `main` (`316e256` / `v0.9.0-fase8`)  
**Status:** Concluída, verificada e pronta para revisão via Pull Request #10 (sem instaladores, sem tag e sem merge até aprovação do Diretor)

---

## 1. Resumo Executivo

A Fase 9 preparou a fundação arquitetural para expansão de conteúdo do Degrau (catálogo unificado de trilhas, pré-requisitos, liberação manual pelo responsável, layout `blank`, cartão de exemplo resolvido em tela e papel A4, e esquema de banco aberto para novas trilhas) e entregou a 5ª trilha completa — **Múltiplos e divisores (`factors`)**, com 8 etapas progressivas (`factors.01` a `factors.08`) cobrindo sequências de múltiplos, MMC e MDC.

A versão `0.9.0` em teste real de 14 dias não foi tocada (`main` intocada, nenhum instalador gerado).

### Matriz de Cobertura

| Entrega | Status | Evidência principal |
| :--- | :--- | :--- |
| ADR-0008 (catálogo, pré-requisitos, layout, `ENGINE_VERSION = 2`) | Entregue | `docs/decisions/0008-catalogo-trilhas-prerequisitos-layout-e-motor-v2.md` |
| ADR-0009 (migração `0004`, auditoria de `CHECK`s `0001`–`0003`, cópia pré-migração) | Entregue | `docs/decisions/0009-migracao-0004-catalogo-trilhas-aberto-e-copia-pre-migracao.md` |
| Migração `0004_open_track_catalog.sql` + `CURRENT_MAX_MIGRATION = 4` + `<db>.pre-migration-v<N>` | Entregue | `crates/store-sqlite/migrations/0004_open_track_catalog.sql`, `crates/store-sqlite/src/lib.rs`, `backup.rs` |
| Catálogo unificado (`levels::track_catalog()`) e eliminação de listas fixas de 4 trilhas | Entregue | `crates/core/src/levels/mod.rs`, `services/{catalog,block,daily,reports}.rs`, frontend dinâmico |
| Pré-requisitos (`mul >= 05` e `div >= 02`), erro `track_locked`, liberação manual no Painel | Entregue | `crates/core/src/services/catalog.rs`, `src/routes/+page.svelte`, `src/routes/panel/+page.svelte` |
| Campo aditivo `layout: equation \| blank` (sem heurísticas de texto; compatível com snapshots v1) | Entregue | `crates/core/src/engine/question.rs`, `block/+page.svelte`, `placement/+page.svelte`, `PrintableWorksheetDoc.svelte` |
| Cartão de exemplo resolvido (`StageIntroCard`, `intro_seen`, "Ver exemplo" antes do bloco, caixa P&B A4 1 página) | Entregue | `src/lib/ui/StageIntroCard.svelte`, `src/lib/i18n/locales/pt-BR.json`, `PrintableWorksheetDoc.svelte`, `src/app.css` |
| Motor v2 (`ENGINE_VERSION = 2`), gerador `factors.01..08`, golden v1 intacto + golden v2 | Entregue | `crates/core/src/engine/generators/factors.rs`, `golden/engine_v1_blocks.json` (intacto), `golden/engine_v2_factors.json` |
| 4 novos comandos IPC (51 contratos validados) + versão `0.10.0` alinhada | Entregue | `src-tauri/src/commands/catalog.rs`, `panel.rs`, `contracts.rs`, 51 fixtures JSON |
| Testes completos (Rust, Vitest, Playwright E2E com PDF A4 de 1 página) | Entregue | `phase9_factors_engine_tests.rs`, `phase9_migration_and_tracks_tests.rs`, `phase9.spec.ts`, `e2e/smoke.spec.ts` |

---

## 2. Decisões e ADRs

- **ADR-0008 (`0008-catalogo-trilhas-prerequisitos-layout-e-motor-v2.md`):** formaliza o catálogo unificado de trilhas, regras de pré-requisito e desbloqueio (`prerequisite_met`, `has_progress`, `parent_unlocked`, `locked`), o campo aditivo `QuestionLayout` (`equation` | `blank`), o cartão de exemplo resolvido em tela/A4 e o incremento `ENGINE_VERSION = 2` preservando bit-a-bit as 30 etapas v1.
- **ADR-0009 (`0009-migracao-0004-catalogo-trilhas-aberto-e-copia-pre-migracao.md`):** audita todos os `CHECK` das migrações congeladas `0001`–`0003` (somente `track` muda nas 3 tabelas), registra a descoberta empírica de que `sqlx-sqlite 0.8.6` ignora `-- no-transaction` e envolve toda migração em transação — motivo pelo qual `run_migrations` alterna `PRAGMA foreign_keys = OFF/ON` fora da transação em conexão dedicada e executa `PRAGMA foreign_key_check` pós-migração —, aplica `DROP` antes de `RENAME` para preservar `attempt.block_result_id -> block_result(id)`, e institui a cópia permanente `<db>.pre-migration-v<N>` antes de migrar bancos existentes.
- **Zero dependências novas** (Rust e JS). `capabilities/default.json` mantido em `["core:default"]`.

---

## 3. Alterações Principais

- **Banco e migrações:** `crates/store-sqlite/migrations/0004_open_track_catalog.sql`, `crates/store-sqlite/src/lib.rs` (`CURRENT_MAX_MIGRATION = 4`, cópia pré-migração, `run_migrations` com `foreign_keys` fora da transação + `foreign_key_check`), `crates/store-sqlite/src/backup.rs` (`pre_migration_path`, `inspect_sqlite_backup_with_max_version`). Migrações `0001`–`0003` intactas.
- **Core Rust:** `Track::Factors`, `QuestionLayout`, `ENGINE_VERSION = 2`, `generators/factors.rs`, `levels::track_catalog()`, `CoreError::track_locked`, `services/catalog.rs` (`list_track_catalog`, `get_track_status`, `set_track_unlocked`, `mark_stage_intro_seen`), guarda `require_track_unlocked` em `start_block`, `start_placement`, `create_worksheets` e `create_placement_worksheet`, e exclusão de trilhas bloqueadas de `next_track`.
- **IPC Tauri (51 comandos):** `list_track_catalog`, `get_track_status`, `set_track_unlocked`, `mark_stage_intro_seen`, contratos e fixtures JSON, alinhamento de versão para `0.10.0`.
- **Frontend Svelte 5:** `StageIntroCard.svelte`, catálogo dinâmico em Home/Folhas/Nivelamento, bloqueio calmo com cadeado, layout `blank` inline sem `= ____` na tela e no papel A4, caixa `Exemplo` P&B 12 pt na folha A4 (1 página exata), seção **Trilhas liberadas** no Painel dos Pais, 8 nomes/exemplos pt-BR exatos e etiquetas `multiples`/`lcm`/`gcd`.
- **Documentação:** `docs/02-modelo-dados.md`, `docs/03-regras-negocio.md`, `docs/05-roadmap.md`, `README.md`, ADRs `0008` e `0009`.

---

## 4. Verificação

- **`pnpm verify`**: **13/13 PASSOU** (versões `0.10.0`, `svelte-check` 0 erros/0 avisos, `prettier` + `eslint`, 0 cores hardcoded em 26 `.svelte`, Vitest 7/7 arquivos / 46/46 testes, `vite build`, 0 mocks no build, `check-offline`, `check-migrations`, `cargo fmt`, `cargo clippy -D warnings`, capabilities `["core:default"]`, `cargo test --workspace` 59/59 testes).
- **`pnpm test:e2e`**: **6/6 PASSOU** (5 fluxos existentes + novo fluxo E2E da Fase 9 validando bloqueio, liberação com PIN, `StageIntroCard` uma vez, layout `blank`, ausência de "Ver exemplo" durante questões, caixa `Exemplo` na folha A4, ausência de `= ____`, PDF A4 com exatamente 1 página, zero requisições externas e zero `pageerror`).
- **`pnpm tauri build --no-bundle`**: binário release compilado sem gerar instaladores (`.exe`/`.msi` não gerados nesta fase, conforme regra de convivência com a `0.9.0`).
- **Testes novos:**
  - `crates/core/tests/phase9_factors_engine_tests.rs`: 8 etapas × 1.000 seeds × 20 questões (160.000 questões) conferidas contra implementações independentes de Euclides e força bruta, ordem aleatória, sem 0/1, zero repetições no bloco, `check_answer`, golden v1 intacto e golden v2 congelado (`engine_v2_factors.json`).
  - `crates/store-sqlite/tests/phase9_migration_and_tracks_tests.rs`: migração sintética v3 → v4 via `init_db`, `<db>.pre-migration-v3`, igualdade linha a linha de todas as tabelas, índices em `sqlite_master`, inserção de `'factors'`, rejeição de trilha em branco, rejeição de `attempt` órfão por FK, restauração de backup v3 (migrando para v4), rejeição de backup v4 por app máximo v3 (`newer_than_app`), pré-requisitos, liberação manual, `intro_seen` e compatibilidade com snapshot v1 sem `layout`.
  - `src/routes/phase9.spec.ts` e `src/lib/data/contracts.spec.ts` (51 contratos).

---

## 5. Como Testar

1. Revisar o PR #10 e os checks do CI (3/3 verdes).
2. Localmente na branch `fase-9-novas-trilhas`, rodar `pnpm dev`: criar um aluno, conferir a 5ª trilha **Múltiplos e divisores** bloqueada com cadeado, abrir o **Painel dos pais**, criar PIN, clicar em **Liberar** na seção **Trilhas liberadas**, voltar ao início e iniciar **Múltiplos e divisores** (conferir `StageIntroCard` na 1ª vez, layout `blank` inline, ausência de "Ver exemplo" durante as contas e presença de "Ver exemplo" antes do 2º bloco).
3. Em **Folhas para imprimir**, gerar 1 folha de `factors.01` e conferir a caixa **Exemplo** P&B abaixo do cabeçalho, a ausência de `= ____` nas sequências e o encaixe em 1 página A4.

---

## 6. Pendências e Riscos

### Riscos da migração
- A migração `0004` reconstrói `student_progress`, `block_result` e `worksheet` sob `PRAGMA foreign_keys = OFF` dentro de uma única transação do `sqlx-sqlite`, com restauração incondicional de `PRAGMA foreign_keys = ON` e `PRAGMA foreign_key_check` logo após.
- Antes de aplicar a `0004` em qualquer banco existente, o boot grava automaticamente `<db>.pre-migration-v3` (via `WAL checkpoint` + `VACUUM INTO`); se essa cópia falhar, o boot aborta sem alterar o banco original.
- A troca `0.9.0 → 0.10.0` é unidirecional em backups: o app `0.10.0` restaura backups da `0.9.0` (v3 → v4), mas a `0.9.0` recusa backups gerados na `0.10.0` com `newer_than_app`.
- Recomenda-se guardar um backup manual da `0.9.0` ao término do teste real de 14 dias antes de instalar a `0.10.0` quando ela for aprovada.

### Fora de escopo / Aguardando aprovação
- Nenhum instalador `.exe`/`.msi` foi gerado e a tag `v0.10.0-fase9` ainda **não** foi criada; ambas aguardam aprovação explícita do Diretor no PR #10.
- Impressão física em WebView2 real na `0.10.0` será validada apenas quando o Diretor aprovar a geração dos instaladores.

---

## 7. Fechamento

- **Tag:** pendente de aprovação do Diretor (`v0.10.0-fase9` será criada somente após aprovação e merge do PR #10).
- **DoD:** código, documentação, ADRs `0008`/`0009`, `pnpm verify` (13/13), `pnpm test:e2e` (6/6) e `pnpm tauri build --no-bundle` verificados.
