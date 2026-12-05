# Relatório da Fase 7 — Painel dos Pais

**Branch:** `fase-7-painel-pais`
**Base:** `main` (`0b3a008` / `v0.7.0-fase6`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Entrega completa do **Painel dos Pais** no Degrau `0.8.0`, mantendo o aplicativo 100% local, sem novas migrações SQLite e com uma única adição controlada de criptografia (`argon2` + `getrandom`, documentada em ADR-0007):

- **Proteção por PIN e recuperação (Seção 2)**: PIN numérico de 4 a 6 dígitos com hash **Argon2id** (`m=19456 KiB, t=2, p=1`, sal OS RNG 16 bytes), código de recuperação de 12 símbolos alfanuméricos não ambíguos (`XXXX-XXXX-XXXX`) exibido apenas uma vez com confirmação obrigatória (`"Guardei o código"`), bloqueio progressivo persistido (`5ª => 60s`, `6ª => 300s`, `7ª => 900s`, `8ª+ => 3600s`) que não executa `verify` enquanto ativo e compartilha o contador entre PIN e código de recuperação, sessão em memória (1 sessão ativa por vez, timeout de 10 minutos por ociosidade renovado por uso) e auditoria sem segredos nem PII (`pin_created`, `pin_changed`, `pin_reset`, `panel_locked_out`).
- **Relatórios e consultas agregadas (Seção 3)**: `list_panel_students` (ativos e arquivados), `get_student_overview`, `get_daily_activity` (série contínua de dias locais incluindo zeros), `get_streaks` (sequência atual e maior sequência em todo o histórico), `get_common_errors` (top 5 tags com fallback `"other"` + top 10 contas erradas com limiar `total_count >= 2` e desempate inteiro exato), `get_block_history` (paginado até 50 itens com `short_code` via `LEFT JOIN worksheet`) e `get_block_detail`. Todos exigem token válido de sessão do painel e usam aritmética inteira exata.
- **Interface do Painel (`/panel`) e Relatório Imprimível A4 (`/panel/report`) (Seção 4)**: botão discreto `"Painel dos pais"` no cabeçalho, portão de entrada com `NumericKeypad` + teclado físico + contagem regressiva `mm:ss` + `"Esqueci o PIN"`, dashboard com seletor de aluno (incluindo arquivados) e período (`7 | 30 | 90` dias), visão por trilha, gráfico de barras puro em CSS/HTML (sem biblioteca de gráficos, com alternância Blocos/Minutos e tabela acessível), seção `"Para treinar mais"` sem linguagem culpabilizante, histórico clicável com diálogo de detalhe por conta, diálogo `"Alterar PIN"`, bloqueio automático por inatividade preservando seleções, e relatório A4 retrato P&B imprimível via `window.print()` em 1–2 páginas.
- **Unificação de versão `0.8.0`**: alinhada entre `package.json`, `crates/core/Cargo.toml`, `crates/store-sqlite/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, fixtures e README.

---

## 2. Decisões e ADRs

- **Criado [`ADR-0007`](../decisions/0007-hash-pin-argon2id-e-modelo-de-ameaca.md)** (*Hash de PIN com Argon2id e modelo de ameaça do Painel dos Pais*):
  - Documenta a escolha de `argon2 = "0.5"` (`default-features = false, features = ["alloc", "password-hash"]`) e `getrandom = "0.2"` (já presente no `Cargo.lock`), totalizando apenas **3 crates transitivas novas** (`argon2 v0.5.3`, `blake2 v0.10.6`, `password-hash v0.5.0`).
  - Explicita o modelo de ameaça: o PIN protege o painel contra abertura acidental pela criança no mesmo computador; não criptografa o banco SQLite em repouso.
  - Define parâmetros de produção (`m=19456 KiB`, `t=2`, `p=1`) e a injeção do trait `PinHasher` para uso de parâmetros reduzidos (`m=256 KiB, t=1, p=1`) e contagem de verificações exclusivamente nos testes.
- **Documentação atualizada**:
  - [`docs/02-modelo-dados.md`](../02-modelo-dados.md): novas chaves de `setting` (`parent_pin_hash`, `parent_recovery_hash`, `parent_pin_failures`, `parent_pin_locked_until`).
  - [`docs/03-regras-negocio.md`](../03-regras-negocio.md): adicionada seção `16. Painel dos Pais` (§16.1–§16.3), incluindo nota sobre o PIN em backups/restaurações.
  - [`README.md`](../../README.md): adicionadas nota sobre PIN em backups e seção `## Painel dos Pais`.
- **Sem desvios de escopo**: zero migrações SQLite novas (`0001`–`0003` congeladas), zero bibliotecas de gráficos, `src-tauri/capabilities/default.json` mantido em `["core:default"]`, zero `unwrap`/`expect`/`panic!` em produção, zero `any` no TypeScript, zero cores hardcoded em `.svelte`.

---

## 3. Alterações Principais

- **Core (`crates/core`)**:
  - [`crates/core/src/services/panel.rs`](../../crates/core/src/services/panel.rs): `PinHasher`, `Argon2PinHasher`, `PendingPanelSessions`, `setup_parent_pin`, `unlock_parent_panel`, `lock_parent_panel`, `change_parent_pin`, `reset_parent_pin`, `get_panel_status`.
  - [`crates/core/src/services/reports.rs`](../../crates/core/src/services/reports.rs): `list_panel_students`, `get_student_overview`, `get_daily_activity`, `get_streaks`, `get_common_errors`, `get_block_history`, `get_block_detail`.
  - [`crates/core/src/domain/mod.rs`](../../crates/core/src/domain/mod.rs), [`crates/core/src/error.rs`](../../crates/core/src/error.rs), [`crates/core/src/store/mod.rs`](../../crates/core/src/store/mod.rs), [`crates/core/src/services/mod.rs`](../../crates/core/src/services/mod.rs), [`crates/core/src/services/daily.rs`](../../crates/core/src/services/daily.rs), [`crates/core/src/lib.rs`](../../crates/core/src/lib.rs).
- **Adaptador SQLite (`crates/store-sqlite`)**:
  - [`crates/store-sqlite/src/reports.rs`](../../crates/store-sqlite/src/reports.rs) e [`crates/store-sqlite/src/lib.rs`](../../crates/store-sqlite/src/lib.rs): implementação de `ReportStore` reutilizando os índices existentes (`idx_block_result_student_track_created`, `idx_attempt_block_result`).
- **Tauri IPC (`src-tauri`)**:
  - [`src-tauri/src/commands/panel.rs`](../../src-tauri/src/commands/panel.rs) (6 comandos) e [`src-tauri/src/commands/reports.rs`](../../src-tauri/src/commands/reports.rs) (7 comandos), registrados em [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs) e validados em [`src-tauri/src/contracts.rs`](../../src-tauri/src/contracts.rs) (44 comandos com 44 fixtures JSON em `src/lib/data/fixtures/contracts/`).
- **Frontend (`src/`)**:
  - Portas de dados e mocks DEV-only: `panel-repository.ts`, `tauri-panel-repository.ts`, `mock-panel-repository.ts`, `report-repository.ts`, `tauri-report-repository.ts`, `mock-report-repository.ts`, `src/lib/data/types.ts`, `src/lib/data/index.ts`.
  - Estado de sessão e formatação: [`src/lib/panel/session.svelte.ts`](../../src/lib/panel/session.svelte.ts) e [`src/lib/panel/format.ts`](../../src/lib/panel/format.ts).
  - Telas e componentes: [`src/routes/panel/+page.svelte`](../../src/routes/panel/+page.svelte), [`src/routes/panel/report/+page.svelte`](../../src/routes/panel/report/+page.svelte), [`src/lib/ui/PrintableReportDoc.svelte`](../../src/lib/ui/PrintableReportDoc.svelte), entrada no cabeçalho em [`src/routes/+layout.svelte`](../../src/routes/+layout.svelte), estilos P&B em [`src/app.css`](../../src/app.css), i18n completo em [`src/lib/i18n/locales/pt-BR.json`](../../src/lib/i18n/locales/pt-BR.json).
  - Verificador de build: [`scripts/check-no-mocks-in-build.js`](../../scripts/check-no-mocks-in-build.js) atualizado com `MockPanelRepository`, `MockReportRepository`, `resetMockPanelState` e `0.8.0-dev`.

---

## 4. Verificação

- **`pnpm verify`**: **PASSOU (13/13)** — alinhamento `0.8.0`, `svelte-check` (0 erros/0 avisos), `prettier` + `eslint` (0 erros/0 avisos), `check-no-hardcoded-colors`, Vitest (`38/38` em 6 arquivos), `vite build`, `check-no-mocks-in-build`, `check-offline`, `test-check-offline`, `check-migrations`, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` (0 avisos) e `cargo test --workspace` (100% verde).
- **`pnpm test:e2e`**: **PASSOU (4/4)** em 11,3s — fluxos completos das Fases 4, 5, 6 e 7 com zero requisições externas e zero erros de página.
- **Build release `0.8.0`**: `pnpm tauri build --no-bundle` validado com compilação limpa do binário `degrau-app.exe`.

### Tempos reais do teste de carga (5.000 blocos / 100.000 tentativas — perfil debug)

Executado com `cargo test -p degrau-store-sqlite --test phase7_parent_panel_tests -- --nocapture` em banco SQLite temporário populado com 5.000 `block_result` e 100.000 `attempt` distribuídos ao longo de 500 dias (900 blocos / 18.000 tentativas na janela de 90 dias):

| Consulta | Tempo medido (debug) | Limite exigido | Status |
| :--- | ---: | ---: | :---: |
| `get_student_overview(90)` | `93 ms` | `< 500 ms` | OK |
| `get_daily_activity(90)` | `18 ms` | `< 500 ms` | OK |
| `get_streaks` | `90 ms` | `< 500 ms` | OK |
| `get_common_errors(90)` | `119 ms` | `< 500 ms` | OK |
| `get_block_history(50, 0)` | `8 ms` | `< 500 ms` | OK |
| `get_block_detail` | `1 ms` | `< 500 ms` | OK |

### Matriz de Cobertura (Seção 5 -> Teste que cobre)

| Item exigido (Seção 5) | Arquivo / Nome do teste que cobre |
| :--- | :--- |
| Validação de PIN (4, 5, 6 aceitos; 3, 7, letras, vazio, confirmação diferente rejeitados sem gravar) e setup duplicado | `crates/store-sqlite/tests/phase7_parent_panel_tests.rs` :: `pin_validation_and_duplicate_setup_rules` |
| Bloqueio progressivo exato (`5ª=60s`, `6ª=300s`, `7ª=900s`, `8ª+=3600s`), curto-circuito de `verify` durante bloqueio, persistência após reinício, fim do bloqueio ao avançar `Clock`, compartilhamento de contador entre PIN e recuperação, zeragem no sucesso | `crates/store-sqlite/tests/phase7_parent_panel_tests.rs` :: `progressive_lockout_skips_verify_persists_across_restart_and_shares_counter` |
| Sessão única por vez, timeout de 10 min, renovação por uso, invalidação em `lock_parent_panel`/`change_parent_pin`, `change_parent_pin` com PIN errado incrementa falhas, invalidação do código antigo após troca, `reset_parent_pin` com normalização, higiene total de segredos em `audit_log` e DTOs | `crates/store-sqlite/tests/phase7_parent_panel_tests.rs` :: `change_reset_recovery_invalidation_sessions_and_secret_hygiene` |
| Relatórios multi-dia (tela + papel), 3 fusos (`-180`, `0`, `+840`), acurácia floor, série contínua com zeros, `current` e `longest` streak (incluindo hoje sem bloco), top tags com vírgula e `"other"`, top contas erradas com limiar `>= 2` e desempates, paginação + `short_code`, detalhe de papel com `given_answer = None`, aluno arquivado consultável, aluno sem dados, validação de `range_days`/`tz`, guarda de token nos 7 comandos de relatório | `crates/store-sqlite/tests/phase7_parent_panel_tests.rs` :: `reports_aggregation_timezones_paper_detail_archived_and_auth_guards` |
| Desempenho com 5.000 blocos e 100.000 tentativas (`< 500 ms` em todas as consultas) | `crates/store-sqlite/tests/phase7_parent_panel_tests.rs` :: `performance_5000_blocks_100000_attempts_under_500ms` |
| 44 contratos IPC Rust <-> TypeScript sem vazamento de hash/PIN | `src-tauri/src/contracts.rs` :: `all_registered_commands_have_valid_json_fixtures` e `src/lib/data/contracts.spec.ts` |
| UI do portão (criar PIN, código único + checkbox, erro calmo, bloqueio regressivo, Esqueci o PIN), dashboard + tabela acessível, bloqueio automático preservando seleções, `PrintableReportDoc` | `src/routes/panel/panel.spec.ts` (5 testes) |
| Ausência de palavras culpabilizantes (`falha`, `fraco`, `ruim`, `erro grave`, `reprovado`) nas chaves `panel.*`, `report.*` e `errorTags.*` | `src/routes/panel/panel.spec.ts` :: `não usa nenhuma palavra culpabilizante nas chaves i18n de panel, report e errorTags` |
| Fluxo E2E completo (`/panel`, `/panel/report`, PDF A4 de 1–2 páginas, bloqueio manual, 5 erros -> bloqueio -> desbloqueio, Esqueci o PIN, zero requisições externas) | `e2e/smoke.spec.ts` :: `Fluxo E2E — Painel dos Pais, PIN, Relatórios e PDF A4 (Fase 7)` |

---

## 5. Como Testar

1. Execute `pnpm verify` e `pnpm test:e2e` para validar toda a suíte automatizada.
2. Execute `pnpm tauri dev` (ou gere os instaladores após aprovação na `main`):
   - Na tela inicial, clique no botão discreto **Painel dos pais** no cabeçalho.
   - Crie um PIN de 4 a 6 dígitos, anote o código de recuperação exibido uma única vez, marque **"Guardei o código"** e entre no painel.
   - Alterne alunos (ativos e arquivados) e períodos (`7`, `30`, `90` dias), clique em um bloco no histórico para ver cada conta respondida e alterne o gráfico entre **Blocos por dia**, **Minutos por dia** e **Ver dados em tabela**.
   - Clique em **Relatório para imprimir**, depois em **Imprimir** -> **Salvar como PDF** e confira o layout A4 retrato em P&B (1–2 páginas).
   - Bloqueie o painel, teste 5 erros seguidos para confirmar a contagem regressiva `01:00` e, após o término ou via **Esqueci o PIN**, redefina o PIN usando o código de recuperação anotado.

---

## 6. Pendências, Riscos e Validação Real no Executável Release

- **O que FOI executado automaticamente nesta fase:**
  - Compilação limpa do binário release `0.8.0` (`pnpm tauri build --no-bundle` -> `target/release/degrau-app.exe`).
  - `pnpm verify` (13/13), carga de 5.000 blocos / 100.000 tentativas (`< 120 ms` em debug) e `pnpm test:e2e` (4/4 no Chromium, incluindo `page.pdf({ format: "A4" })` confirmando 1–2 páginas e zero requisições externas).
- **O que NÃO foi executado interativamente no executável release `degrau-app.exe` (fica para validação do Diretor):**
  - Criação de PIN e código de recuperação pela janela nativa do `degrau-app.exe`.
  - Navegação interativa no Painel dos Pais com dados reais gravados no banco desktop.
  - Impressão / **"Salvar como PDF"** do relatório (`/panel/report`) pelo diálogo nativo do WebView2.
- **Roteiro rápido para validação manual pelo Diretor no executável:**
  1. Abrir o Degrau, criar/usar um aluno e concluir pelo menos 1 bloco na tela (ou corrigir 1 folha).
  2. Clicar em **Painel dos pais** no cabeçalho, criar um PIN de 4–6 dígitos, anotar o código de recuperação exibido uma vez, marcar **"Guardei o código"** e entrar.
  3. Conferir cartões por trilha, gráfico de atividade, seção **Para treinar mais** e clique em um bloco do histórico.
  4. Clicar em **Relatório para imprimir** -> **Imprimir** -> **"Salvar como PDF"** e verificar layout A4 retrato em P&B (1–2 páginas).
  5. Clicar em **Bloquear painel**, errar o PIN 5 vezes (conferir contagem `01:00`) e testar **Esqueci o PIN** após o bloqueio expirar.
- **Backup contendo PIN**: como documentado no `README.md` e em `docs/03-regras-negocio.md`, o hash do PIN acompanha o banco exportado em backups; restaurar um backup antigo restaura o PIN daquele arquivo.

---

## 7. Fechamento

- **Tag criada:** `v0.8.0-fase7` (no commit final da branch `fase-7-painel-pais`).
- **DoD (4 níveis) conferido:**
  - Nível 1 (Código e Arquitetura): core sem Tauri/sqlx, zero `unwrap`/`expect`/`panic!` em produção, capabilities em `["core:default"]`, ADR-0007 aprovado para `argon2` + `getrandom`.
  - Nível 2 (Qualidade Automatizada): `pnpm verify` 13/13 verde, `pnpm test:e2e` 4/4 verde, carga de 5.000 blocos `< 120 ms` em debug.
  - Nível 3 (Documentação e Contratos): 44 fixtures sincronizadas, `docs/02-modelo-dados.md`, `docs/03-regras-negocio.md`, `ADR-0007` e `README.md` atualizados.
  - Nível 4 (Entrega e Revisão): PR #8 aberto contra `main` aguardando CI 3/3 verde e aprovação explícita do Diretor antes de qualquer merge.
