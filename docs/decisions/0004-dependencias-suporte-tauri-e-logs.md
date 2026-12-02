# ADR-0004: Dependências de Suporte Tauri, Logs e Primitivas Base

## Contexto

A definição da stack obrigatória no `AGENTS.md` estabelece os frameworks principais do Degrau (Tauri 2, SvelteKit 2, Svelte 5, Tailwind 4, SQLite/`sqlx`, Vitest, Playwright) e determina que nenhuma dependência externa à lista pode ser adicionada sem um ADR formal aprovado em `docs/decisions/`.

Na Fase 0 (Fundação), a arquitetura exige requisitos operacionais críticos no aplicativo desktop (no mesmo padrão do EventRent):

1. **Logs em arquivo com rotação diária**: em compilação `release` no Windows não há console (`stdout`), exigindo registro estruturado em arquivo na pasta de dados local (`<app_data_dir>/logs/`) sem nunca gravar dados pessoais da criança.
2. **Diálogo nativo de erro no boot**: caso a inicialização do diretório de dados ou do banco SQLite falhe antes de a interface carregar, o usuário deve receber uma caixa de diálogo nativa do sistema operacional com o motivo e o caminho dos logs.
3. **Instância única**: impedir múltiplas instâncias simultâneas do aplicativo acessando o mesmo banco SQLite local, restaurando e focando a janela principal existente quando uma segunda abertura ocorrer.
4. **Primitivas base de engenharia**: traits assíncronas, serialização IPC, UUID v7, datas UTC ISO-8601, erros tipados sem `unwrap()`/`expect()` e tooling padrão de lint/testes do frontend.

## Decisão

Formalizar e autorizar o uso das seguintes dependências de suporte:

### Plugins Tauri e Observabilidade (`src-tauri`)

- `tauri-plugin-single-instance` (`2`): garante instância única do processo desktop e foca a janela `main` já aberta.
- `tauri-plugin-dialog` (`2`): exibe caixa de diálogo nativa de erro exclusivamente pelo backend Rust em caso de falha fatal na inicialização.
- `tracing` (`0.1`): instrumentação de logs estruturados.
- `tracing-subscriber` (`0.3`): pipeline de assinatura/filtragem (`env-filter`, `fmt`, `registry`).
- `tracing-appender` (`0.2`): escrita assíncrona não bloqueante com rotação diária (`rolling::daily`) mantendo `WorkerGuard` vivo em `OnceLock`.

### Primitivas Base do Workspace Rust e Frontend

- **Rust (`crates/core`, `crates/store-sqlite`, `src-tauri`)**: `async-trait`, `tokio`, `serde`, `serde_json`, `uuid` (feature `v7`), `chrono`, `thiserror`. Mantém-se a proibição estrita de `tauri`, `sqlx` e crates de aleatoriedade (`rand`) em `crates/core`.
- **Frontend (`devDependencies`)**: `@tauri-apps/api`, `@tauri-apps/cli`, `jsdom`, `@testing-library/jest-dom`, `eslint`, `@eslint/js`, `typescript-eslint`, `eslint-plugin-svelte`, `eslint-config-prettier`, `globals`, `prettier`, `prettier-plugin-svelte`, `svelte-check`, `typescript`.

### Menor Privilégio (Capabilities)

- Confirma-se que `src-tauri/capabilities/default.json` permanece **estritamente** em `["core:default"]`. Tanto `tauri-plugin-single-instance` quanto o diálogo nativo de boot via `tauri-plugin-dialog` operam exclusivamente no lado Rust, sem conceder permissões adicionais ao WebView/frontend.

### Regra Permanente de Governança

- Daqui em diante, qualquer nova dependência fora da lista do `AGENTS.md` e deste ADR exige a criação e aprovação do ADR correspondente **antes** da inclusão em `Cargo.toml` ou `package.json`.

## Consequências

- **Positivas**: diagnóstico rastreável em produção sem expor PII, prevenção de falhas silenciosas no boot, proteção contra concorrência de processos no SQLite local e superfície de permissões do frontend mantida no mínimo estrito (`core:default`).
- **Atenção**: o `WorkerGuard` do `tracing-appender` precisa permanecer vivo por todo o ciclo de vida do processo (`OnceLock<WorkerGuard>`) para garantir o flush completo dos registros em disco.
