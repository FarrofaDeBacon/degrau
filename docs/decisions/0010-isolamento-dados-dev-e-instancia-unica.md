# ADR-0010: Isolamento de Dados de Desenvolvimento (`DEGRAU_DATA_DIR`) e Instância Única

- **Status:** Aceito
- **Data:** 2026-12-06
- **Escopo:** Isolamento de dados em desenvolvimento e validação (versão `0.10.0`, antes da Fase 10)

## Contexto

Com a versão `0.9.0` instalada em uso real no Windows (`%APPDATA%\com.degrau.desktop`), rodar `pnpm tauri dev`, um binário release avulso ou scripts de validação na mesma máquina sem isolamento compartilharia o mesmo diretório de dados (`degrau.db`, `logs/`, `pre-migration`, `restore-pending`). Uma versão em desenvolvimento (ex.: `0.10.0`, esquema v4) poderia migrar o banco real do aluno e impedir que a versão instalada (`0.9.0`, esquema v3) voltasse a abri-lo.

## Decisão 1: Resolução e Isolamento do Diretório de Dados

A resolução do diretório de dados e logs no boot (`src-tauri/src/lib.rs`, função pura `resolve_app_data_dir`) passa a seguir estas regras em ordem estrita:

1. **Variável de ambiente `DEGRAU_DATA_DIR` (em qualquer build — `debug` ou `release`):**
   - Quando definida, substitui integralmente o diretório de dados (`degrau.db`) e de logs (`logs/`).
   - **Validação obrigatória:** não pode estar vazia, deve ser um **caminho absoluto**, deve existir como diretório ou ser criável, e **nunca** pode apontar para o diretório real da instalação (`%APPDATA%\com.degrau.desktop`) nem para um subdiretório dentro dele (comparação normalizada lexicalmente, canônica quando existente, e insensível a maiúsculas/minúsculas no Windows). Se inválida, a inicialização é abortada antes de abrir ou criar qualquer arquivo.
2. **Build de desenvolvimento (`debug_assertions`) sem `DEGRAU_DATA_DIR`:**
   - Usa automaticamente o diretório irmão `com.degrau.desktop.dev` (ex.: `%APPDATA%\com.degrau.desktop.dev`), **nunca** o diretório real `com.degrau.desktop`.
3. **Build de produção (`!debug_assertions`) sem `DEGRAU_DATA_DIR`:**
   - Usa o diretório real do sistema (`com.degrau.desktop`), preservando o comportamento esperado pelo usuário final.

## Decisão 2: Instância Única (`tauri-plugin-single-instance`)

- O plugin `tauri-plugin-single-instance` utiliza o identificador do aplicativo (`com.degrau.desktop` definido em `src-tauri/tauri.conf.json`) como chave do mutex/socket de instância única no sistema operacional.
- **Limitação registrada:** se o Degrau instalado (`0.9.0`) estiver aberto na mesma sessão do Windows, iniciar um build de desenvolvimento ou um binário release avulso (mesmo com `DEGRAU_DATA_DIR` diferente) ativará a janela da instância já em execução e encerrará o segundo processo — as duas instâncias não rodam simultaneamente.
- **Procedimento seguro de validação na máquina do desenvolvedor:**
  1. Sempre definir `DEGRAU_DATA_DIR` apontando para um diretório temporário dedicado (ex.: `$env:DEGRAU_DATA_DIR = "$env:TEMP\degrau-dev-test"`).
  2. Só fechar o Degrau instalado se for estritamente necessário executar o binário desktop; **nunca** ler, abrir, copiar, migrar, apagar ou sobrescrever `%APPDATA%\com.degrau.desktop`.
  3. Preferir `pnpm verify`, `cargo test` (que usa diretórios temporários isolados) e `pnpm test:e2e` (modo web DEV em memória), que não acionam o mutex do Tauri nem tocam no diretório de dados real.

## Consequências

- É impossível que `pnpm tauri dev` ou uma validação configurada com `DEGRAU_DATA_DIR` migre ou corrompa o banco real do aluno em `%APPDATA%\com.degrau.desktop`.
- A regra permanente passa a constar no `AGENTS.md` (regra 21) e na seção de desenvolvimento do `README.md`.
