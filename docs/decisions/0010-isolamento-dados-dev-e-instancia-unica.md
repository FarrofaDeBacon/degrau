# ADR-0010: Isolamento de Dados de Desenvolvimento (`DEGRAU_DATA_DIR`) e Instância Única

- **Status:** Aceito (ampliado com Canal de Build em 2026-12-06)
- **Data:** 2026-12-06
- **Escopo:** Isolamento de dados em desenvolvimento, canal de build (`DEGRAU_CHANNEL`) e instância única

## Contexto

Com a versão `0.9.0` instalada em uso real no Windows (`%APPDATA%\com.degrau.desktop`), rodar `pnpm tauri dev`, um binário release avulso ou scripts de validação na mesma máquina sem isolamento compartilharia o mesmo diretório de dados (`degrau.db`, `logs/`, `pre-migration`, `restore-pending`). Uma versão em desenvolvimento (ex.: `0.10.0`, esquema v4) poderia migrar o banco real do aluno e impedir que a versão instalada (`0.9.0`, esquema v3) voltasse a abri-lo.

## Decisão 1: Resolução e Isolamento do Diretório de Dados

A resolução do diretório de dados e logs no boot (`src-tauri/src/lib.rs`, função pura `resolve_app_data_dir`) passa a seguir estas regras em ordem estrita:

1. **Variável de ambiente `DEGRAU_DATA_DIR` (em qualquer build — `debug` ou `release`):**
   - Quando definida, substitui integralmente o diretório de dados (`degrau.db`) e de logs (`logs/`).
   - **Validação obrigatória:** não pode estar vazia, deve ser um **caminho absoluto**, deve existir como diretório ou ser criável, e **nunca** pode apontar para o diretório real da instalação (`%APPDATA%\com.degrau.desktop`) nem para um subdiretório dentro dele (comparação normalizada lexicalmente, canônica quando existente, e insensível a maiúsculas/minúsculas no Windows). Se inválida, a inicialização é abortada antes de abrir ou criar qualquer arquivo.
2. **Qualquer build fora do canal oficial de produção (`debug_assertions` OU `DEGRAU_CHANNEL != "prod"`) sem `DEGRAU_DATA_DIR`:**
   - Usa automaticamente o diretório irmão `com.degrau.desktop.dev` (ex.: `%APPDATA%\com.degrau.desktop.dev`), **nunca** o diretório real `com.degrau.desktop` — tanto em `debug` quanto em `release` (como `pnpm tauri build --no-bundle`).
3. **Somente build de release no canal oficial de produção (`!debug_assertions` E `DEGRAU_CHANNEL == "prod"`) sem `DEGRAU_DATA_DIR`:**
   - Usa o diretório real do sistema (`com.degrau.desktop`), preservando o comportamento esperado pelo usuário final do instalador oficial.

## Decisão 3: Canal de Build em Tempo de Compilação (`DEGRAU_CHANNEL`) e `pnpm build:installer`

Apenas isolar builds `debug` deixou uma brecha estrutural: um binário `release` compilado localmente (`pnpm tauri build --no-bundle`) aberto sem `DEGRAU_DATA_DIR` ainda acessava `%APPDATA%\com.degrau.desktop`. Para tornar essa falha estruturalmente impossível:

1. **Canal em tempo de compilação (`src-tauri/src/lib.rs` + `src-tauri/build.rs`):**
   - O canal é lido em tempo de compilação via `option_env!("DEGRAU_CHANNEL")` (com `cargo:rerun-if-env-changed=DEGRAU_CHANNEL` em `src-tauri/build.rs`).
   - **SOMENTE** `!cfg!(debug_assertions) && option_env!("DEGRAU_CHANNEL") == Some("prod")` ativa o canal `"prod"` e permite abrir `com.degrau.desktop` quando `DEGRAU_DATA_DIR` está ausente.
   - Qualquer outro valor (variável ausente, vazia, `"dev"`, `"test"`, `"PROD"`, ou qualquer build `debug`) ativa o canal `"test"` e usa `com.degrau.desktop.dev` por padrão.
2. **Identificação visual explícita do canal:**
   - **Título da janela principal:** `"Degrau"` no canal `"prod"` e `"Degrau (teste)"` em qualquer outro build.
   - **`Configurações → Sobre` (`StorageInfo.channel`):** exibe `"Canal: produção"` no canal `"prod"` e `"Canal: teste"` nos demais builds.
3. **Único caminho para gerar instaladores (`pnpm build:installer`):**
   - `scripts/build-installer.js` (acionado exclusivamente por `pnpm build:installer`) é o **único** script do repositório que define `DEGRAU_CHANNEL=prod` e executa `pnpm tauri build`.
   - O CI (`.github/workflows/ci.yml`) permanece no canal de teste (`DEGRAU_CHANNEL` não definido).
   - O verificador `scripts/check-channel.js` (executado em `pnpm verify`) bloqueia qualquer outro script ou workflow que tente definir `DEGRAU_CHANNEL`.

## Decisão 2: Instância Única (`tauri-plugin-single-instance`)

- O plugin `tauri-plugin-single-instance` utiliza o identificador do aplicativo (`com.degrau.desktop` definido em `src-tauri/tauri.conf.json`) como chave do mutex/socket de instância única no sistema operacional.
- **Limitação registrada:** se o Degrau instalado (`0.9.0`) estiver aberto na mesma sessão do Windows, iniciar um build de desenvolvimento ou um binário release avulso (mesmo com `DEGRAU_DATA_DIR` diferente) ativará a janela da instância já em execução e encerrará o segundo processo — as duas instâncias não rodam simultaneamente.
- **Procedimento seguro de validação na máquina do desenvolvedor:**
  1. Sempre definir `DEGRAU_DATA_DIR` apontando para um diretório temporário dedicado (ex.: `$env:DEGRAU_DATA_DIR = "$env:TEMP\degrau-dev-test"`).
  2. Só fechar o Degrau instalado se for estritamente necessário executar o binário desktop; **nunca** ler, abrir, copiar, migrar, apagar ou sobrescrever `%APPDATA%\com.degrau.desktop`.
  3. Preferir `pnpm verify`, `cargo test` (que usa diretórios temporários isolados) e `pnpm test:e2e` (modo web DEV em memória), que não acionam o mutex do Tauri nem tocam no diretório de dados real.

## Consequências

- É estruturalmente impossível que `pnpm tauri dev`, `pnpm tauri build --no-bundle` ou um binário compilado no CI abra, migre ou corrompa o banco real do aluno em `%APPDATA%\com.degrau.desktop` — mesmo se executado por acidente sem `DEGRAU_DATA_DIR`.
- As regras permanentes constam no `AGENTS.md` (regras 21 e 22) e nas seções de desenvolvimento e build do `README.md`.
