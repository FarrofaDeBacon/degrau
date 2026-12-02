# Degrau

Programa de PC, instalável e **100% offline**, de treino de matemática por **maestria progressiva** (Modo Tela e Modo Papel com impressão A4 e correção no aplicativo).

## Stack

- **Desktop & Backend**: Tauri 2 + Rust Workspace (`crates/core`, `crates/store-sqlite`, `src-tauri`) + SQLite (WAL, `foreign_keys = ON`, migrações imutáveis)
- **Frontend**: SvelteKit 2 (`@sveltejs/adapter-static`) + Svelte 5 (runes) + TypeScript strict + Tailwind 4 (tokens OKLCH claro/escuro) + `svelte-i18n` (`pt-BR`)
- **Qualidade & Testes**: `pnpm verify`, Vitest + `@testing-library/svelte`, Playwright, `cargo fmt`, `cargo clippy`, `cargo test`

## Pré-requisitos

- **Node.js** 22+
- **pnpm** 12+
- **Rust** stable (`rustup`, `cargo`, `rustfmt`, `clippy`)
- **Windows 10/11**: Microsoft Edge WebView2 e Visual Studio C++ Build Tools
- **Linux (Ubuntu/Debian)**: `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

## Setup Inicial

```bash
git config core.hooksPath .githooks
pnpm install
```

## Desenvolvimento

- **Aplicativo desktop completo (Tauri + SvelteKit):**
  ```bash
  pnpm tauri dev
  ```
- **Somente interface web em modo DEV (com mocks em memória):**
  ```bash
  pnpm dev
  ```

## Verificação e Testes

Antes de qualquer commit ou push, execute o portão completo de qualidade:

```bash
pnpm verify
```

O comando executa, em sequência:

1. `pnpm check` (`svelte-kit sync` + `svelte-check`)
2. `pnpm lint` (`prettier --check` + `eslint`)
3. `node scripts/check-no-hardcoded-colors.js`
4. `pnpm test:run` (Vitest + contratos IPC)
5. `pnpm build` (build estático de produção, sem mocks)
6. `node scripts/check-no-mocks-in-build.js`
7. `node scripts/check-migrations.js` (congelamento de migrações)
8. `cargo fmt --all -- --check`
9. `cargo clippy --workspace --all-targets -- -D warnings`
10. `cargo test --workspace` (core + suíte de contrato SQLite + contratos IPC)

Para rodar os testes E2E (Playwright):

```bash
pnpm exec playwright install chromium
pnpm test:e2e
```

## Build de Produção e Instalador Windows

```bash
pnpm tauri build
```

Os instaladores Windows (`.msi` / `.exe`) são gerados em `target/release/bundle/`.

Em execução local no Windows, o banco SQLite (`degrau.db`) e os logs diários (`logs/degrau.log.YYYY-MM-DD`) ficam salvos em `%APPDATA%\com.degrau.desktop\`.

## Documentação

- [`AGENTS.md`](AGENTS.md) — regras permanentes de engenharia
- [`docs/00-visao.md`](docs/00-visao.md) a [`docs/05-roadmap.md`](docs/05-roadmap.md) — visão, arquitetura, dados, regras de negócio, design system e roadmap
- [`docs/decisions/`](docs/decisions/) — ADRs
- [`docs/relatorios/`](docs/relatorios/) — relatórios por fase
