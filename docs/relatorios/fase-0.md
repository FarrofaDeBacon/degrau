# Relatório da Fase 0 — Fundação

**Branch:** `fase-0-fundacao`
**Base:** `main` (`83b5deb` / kit inicial)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Toda a fundação técnica, arquitetural e de qualidade prevista na Fase 0 (`docs/05-roadmap.md`) foi implementada e verificada:

- **Scaffold Desktop + Frontend**: Tauri 2 + SvelteKit 2 (`@sveltejs/adapter-static`) + Svelte 5 (runes) + TypeScript strict + Tailwind 4 + `pnpm`.
- **Workspace Rust**: `crates/core` (zero dependência de Tauri e zero dependência de `sqlx`), `crates/store-sqlite` e `src-tauri` (wrapper fino com `AppState` e comandos IPC).
- **Banco SQLite local**: migração `0001_init.sql` (`student`, `setting`, `audit_log`), modo `WAL`, `foreign_keys = ON`, transações atômicas (`TransactionManager` / `run_in_tx`) e suíte genérica de contrato (`run_store_contract_suite`).
- **Fronteira de dados e contratos IPC**: interfaces tipadas em `src/lib/data/`, implementação Tauri `invoke`, mocks isolados estritamente em `import.meta.env.DEV` (eliminados do build de produção) e fixtures JSON validadas em Rust (`cargo test`) e TypeScript (Vitest).
- **Design System & App Shell**: tokens CSS em OKLCH, tema claro/escuro via `mode-watcher`, componentes base (`Button`, `NumericInput`, `Card`, `Badge`, `Dialog`, `Toast`, `ProgressBar`, `StateView`), zero cores hardcoded e 100% dos textos via `svelte-i18n` (`pt-BR`).
- **Robustez operacional desktop**: logs em arquivo com rotação diária (`tracing-appender`, sem PII), instância única (`tauri-plugin-single-instance`), diálogo nativo de erro no boot (`tauri-plugin-dialog`), CSP estrita sem `unsafe-eval` e capability mínima (`core:default`).
- **Qualidade, Testes, CI e Documentação**: `scripts/check-no-hardcoded-colors.js`, `scripts/check-no-mocks-in-build.js`, `scripts/check-migrations.js` (+ `scripts/test-check-migrations.js`), `pnpm verify` via `scripts/verify.js`, hook `.githooks/pre-push`, Vitest, Playwright E2E, workflow GitHub Actions em Ubuntu e Windows e `README.md`.

**Fora do escopo (respeitado integralmente):** motor de exercícios, trilhas, progressão, telas de bloco, folhas de papel, painel dos pais e backup.

---

## 2. Decisões e ADRs

- **ADR-0004 criado** ([`docs/decisions/0004-dependencias-suporte-tauri-e-logs.md`](../decisions/0004-dependencias-suporte-tauri-e-logs.md)): formaliza `tauri-plugin-single-instance`, `tauri-plugin-dialog`, `tracing`, `tracing-subscriber` e `tracing-appender` (além das primitivas base do workspace Rust e tooling de lint/testes do frontend), confirmando que `src-tauri/capabilities/default.json` permanece estritamente em `["core:default"]` e reforçando a regra de que futuras dependências exigem ADR antes da inclusão.
- **Identificador desktop (`com.degrau.desktop`)**: ajustado em `src-tauri/tauri.conf.json` (substituindo `com.degrau.app`) para eliminar o aviso de conflito com extensão `.app` no macOS.
- **Conformidade de dependências**: no frontend foram usadas exclusivamente as bibliotecas da stack do `AGENTS.md` + tooling padrão de lint/typecheck/teste; os componentes base foram escritos em Svelte 5 puro + Tailwind 4 sem bibliotecas extras.
- **Ajuste técnico de ambiente Windows (`vite.config.ts`)**: adicionado `server.watch.ignored: ["**/src-tauri/**", "**/target/**"]` para evitar erro `EBUSY` do watcher do Vite sobre artefatos `.dll` gerados pelo Cargo no `target/` da raiz do workspace durante `pnpm tauri dev`.

---

## 3. Alterações Principais

### Rust Workspace & Banco de Dados
- `Cargo.toml` — workspace com `crates/core`, `crates/store-sqlite` e `src-tauri`.
- `crates/core/src/{lib,error,testing}.rs`, `crates/core/src/{domain,store,services}/mod.rs` — entidades (`Student`, `Setting`, `AuditLogEntry`, `AppStatus`), traits (`StudentStore`, `SettingStore`, `AuditStore`, `TransactionManager`, `TxStoreBundle`), `CoreServices`, `run_in_tx` e `run_store_contract_suite`.
- `crates/store-sqlite/migrations/0001_init.sql` — tabelas `student` (com índice único parcial em `name COLLATE NOCASE WHERE deleted_at IS NULL`), `setting` (`UNIQUE (setting_key)`) e `audit_log`.
- `crates/store-sqlite/src/lib.rs` — `init_db` (WAL + `foreign_keys = ON`), `init_memory_db`, `SqliteStore`, `SqliteTxManager`, testes de contrato e de pragmas SQLite.
- `src-tauri/src/{lib,main,contracts}.rs`, `src-tauri/src/commands/{mod,system}.rs` — `AppState`, logs diários, instância única, diálogo nativo de erro no boot, comandos finos (`get_app_status`, `get_setting`, `set_setting`) e verificação de fixtures de contrato.
- `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/icons/*` — identificador `com.degrau.desktop`, CSP estrita, permissão mínima `core:default` e ícones desktop do Degrau.
- `docs/decisions/0004-dependencias-suporte-tauri-e-logs.md` — ADR formalizando dependências de suporte Tauri, observabilidade em arquivo e confirmação de `capabilities/default.json` em `["core:default"]`.

### Frontend, Design System & Dados
- `src/app.css`, `src/app.html`, `src/lib/theme/tokens.ts` — tokens semânticos OKLCH (claro/escuro), suporte a `prefers-reduced-motion` e base `@media print`.
- `src/lib/ui/*` — `Button`, `NumericInput`, `Card`, `Badge`, `Dialog`, `ToastContainer` + `toast.svelte.ts`, `ProgressBar`, `StateView`.
- `src/lib/data/*` — `SystemRepository`, `TauriSystemRepository`, `MockSystemRepository` (apenas em `import.meta.env.DEV`), `fixtures/contracts/*.json` e `contracts.spec.ts`.
- `src/lib/i18n/{index.ts,locales/pt-BR.json}` — 100% dos textos em `pt-BR`.
- `src/routes/{+layout.ts,+layout.svelte,+page.svelte,page.spec.ts}` — App Shell offline, alternância de tema, guarda desktop-only em produção e demonstração dos componentes base.

### Qualidade, Testes, CI & Documentação
- `scripts/check-no-hardcoded-colors.js`, `scripts/check-no-mocks-in-build.js`, `scripts/check-migrations.js`, `scripts/test-check-migrations.js`.
- `e2e/smoke.spec.ts`, `playwright.config.ts`.
- `.github/workflows/ci.yml` — jobs em `ubuntu-latest` e `windows-latest` (`pnpm verify` + `pnpm test:e2e` + `test-check-migrations.js`) e build Tauri Windows.
- `README.md` — instruções completas de setup, dev, verify, E2E e build.

---

## 4. Verificação

- `pnpm verify`: **10/10 passos passaram** (`svelte-check`, `prettier` + `eslint`, `check-no-hardcoded-colors`, `vitest`, `vite build`, `check-no-mocks-in-build`, `check-migrations`, `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace`).
- `node scripts/test-check-migrations.js`: **4/4 cenários passaram** (alteração, remoção, versão retroativa bloqueadas; nova versão sequencial aceita).
- `pnpm test:e2e`: **1/1 smoke E2E passou** no Chromium (renderização pt-BR, troca de tema claro/escuro, `NumericInput` + Enter + `Toast` + `ProgressBar`, `Dialog` + Escape, zero erros de página e zero requisições externas).
- `pnpm tauri dev`: **verificado** — sobe Vite + binário desktop `degrau-app.exe` e inicializa SQLite + logs diários sem erros.
- `pnpm tauri build`: **verificado** — gerou instaladores Windows:
  - `target/release/bundle/msi/Degrau_0.1.0_x64_en-US.msi` (4,98 MiB)
  - `target/release/bundle/nsis/Degrau_0.1.0_x64-setup.exe` (3,41 MiB)
- Teste em runtime do binário release: confirmada **instância única** (2ª instância encerra imediatamente), criação de `degrau.db` em modo **WAL** (`-wal`/`-shm`) e log rotacionado `logs/degrau.log.YYYY-MM-DD`.

---

## 5. Como Testar

```bash
git checkout fase-0-fundacao
git config core.hooksPath .githooks
pnpm install
pnpm verify
node scripts/test-check-migrations.js
pnpm test:e2e
pnpm tauri dev
pnpm tauri build
```

1. Em `pnpm tauri dev`, verificar a janela **Degrau** abrindo em `pt-BR`, o badge `100% offline`, o status `Pronto` do banco SQLite, a alternância de tema claro/escuro e os componentes interativos (`NumericInput` + Enter, `Dialog` + Escape, `Toast`).
2. Abrir uma segunda instância enquanto o app estiver aberto e confirmar que o processo secundário foca a janela existente e encerra.
3. Conferir os logs diários em `%APPDATA%\com.degrau.desktop\logs\` e o banco `degrau.db` em `%APPDATA%\com.degrau.desktop\`.

---

## 6. Pendências e Riscos

- **Nenhuma pendência bloqueante** dentro do escopo da Fase 0. O aviso anterior do Tauri sobre identificador `.app` foi resolvido com a mudança para `com.degrau.desktop` e as dependências de suporte foram formalizadas no ADR-0004.

---

## 7. Fechamento

- Tag criada: `v0.1.0-fase0`.
- DoD (4 níveis) conferido:
  - Nível 1 (Banco & Armazenamento): migração `0001_init.sql` imutável, índice único parcial `WHERE deleted_at IS NULL`, transações com rollback provado em teste, zero PII em logs.
  - Nível 2 (Core): `crates/core` sem Tauri e sem `sqlx`, `run_store_contract_suite` verde no SQLite.
  - Nível 3 (IPC & Contratos): comandos finos registrados e tipados, fixtures JSON validadas por `cargo test` e Vitest, `capabilities/default.json` apenas com `core:default`, CSP estrita, zero chamadas de rede.
  - Nível 4 (Interface & Experiência): zero cores hardcoded, 100% `svelte-i18n`, foco/teclado/WCAG AA, zero mocks no build de produção, E2E Playwright verde e `pnpm verify` 100% verde.
