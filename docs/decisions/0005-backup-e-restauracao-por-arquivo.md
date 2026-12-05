# ADR-0005: Backup e restauração por arquivo + empacotamento Windows

- **Data:** 2026-12-04
- **Status:** Aceito
- **Contexto:** Fase 6 — Instalador, Backup e Modo Offline

## Contexto e Problema

Seus dados ficam só neste computador. O Degrau não usa internet e seu único repositório de estado é o banco SQLite local (`degrau.db`) em `%APPDATA%\com.degrau.desktop\`. (Nota: o componente WebView2 do Windows, fora do controle do Degrau, pode fazer conexões próprias com a Microsoft; nenhum dado do Degrau é enviado — ver `ADR-0006`.) Famílias precisam de:
1. Exportar uma cópia de segurança consistente do banco sem interromper o uso nem corromper transações em andamento (WAL).
2. Restaurar um backup de forma segura, sem risco de corromper o banco atual, sem expor caminhos arbitrários do sistema de arquivos ao frontend e sem quebrar o controle de instância única (`tauri-plugin-single-instance`).
3. Instalar e atualizar o aplicativo no Windows sem exigir privilégios de administrador, preservando os dados do usuário em atualizações e desinstalações.

## Decisões

### 1. Formato e geração do backup
- O backup é uma cópia consistente e autocontida do banco SQLite gerada via comando SQL nativo `VACUUM INTO`, gravada primeiro em um arquivo temporário ao lado do destino escolhido pelo usuário (ex.: `<destino>.tmp.<uuid>`) e promovida por renomeação atômica (`rename`) sobre o destino final.
- Em caso de erro durante a exportação, o arquivo temporário é removido e nenhum arquivo parcial permanece no destino.
- Nome sugerido padrão no diálogo de salvar: `degrau-backup-AAAAMMDD-HHMMSS.db` (data e hora locais).
- **Sem criptografia no MVP**: o arquivo é um SQLite padrão legível por ferramentas compatíveis. A interface informa explicitamente que o arquivo contém os dados de estudo do aluno e deve ser guardado em local seguro.

### 2. Isolamento de caminhos e diálogos nativos
- Nenhum caminho de arquivo de backup ou restauração passa pelo frontend.
- Os diálogos nativos de salvar (`export_backup`) e abrir (`pick_backup_to_restore`) são invocados exclusivamente pelo backend Rust usando `tauri-plugin-dialog` (já aprovado no ADR-0004), de forma assíncrona (callback/channel) para nunca bloquear a thread principal.
- Nenhuma permissão JavaScript adicional é concedida ao WebView: `src-tauri/capabilities/default.json` permanece estritamente em `["core:default"]`.

### 3. Restauração em duas etapas e troca segura no boot
- **Etapa 1 — Inspeção (`pick_backup_to_restore`)**: o backend abre o diálogo nativo, valida o arquivo escolhido em modo **somente leitura** e retorna ao frontend apenas um `token` efêmero em memória (UUID v7, uso único, invalidado ao encerrar o app) e o resumo estruturado `BackupInfo` (`schema_version`, `students_count`, `blocks_count`, `worksheets_count`, `last_activity_at`, `file_size_bytes`). O caminho do arquivo permanece guardado apenas em memória no backend.
- **Etapa 2 — Preparação (`restore_backup(token)`)**: o backend consome o token (uso único), revalida o arquivo candidato, copia o arquivo para `<db>.restore-pending.tmp` ao lado do banco ativo e o promove atomicamente para `<db>.restore-pending`.
- **Encerramento limpo sem reinício automático**: não se utiliza `app.restart()` do Tauri porque ele conflita com `tauri-plugin-single-instance` no Windows (a nova instância pode encontrar o mutex da instância anterior ainda ativo). Em vez disso, a interface exibe *"Pronto. O Degrau vai fechar; abra-o novamente para concluir"* e o processo encerra com `exit(0)`.
- **Aplicação no boot (`apply_pending_restore`)**: executada na inicialização **antes** de abrir o pool SQLite (`init_db`):
  - Se `<db>.restore-pending` não existir: retorna `NothingPending` (no-op idempotente).
  - Se existir, revalida o arquivo em modo somente leitura:
    - **Válido**: move o banco atual (se existir) para `<db>.pre-restore` (substituindo eventual `.pre-restore` anterior), remove `<db>-wal` e `<db>-shm`, move `<db>.restore-pending` para `<db>`, abre o pool e aplica migrações pendentes (por exemplo, um backup das migrações `0001+0002` recebe `0003` automaticamente). Grava `last_restore_at` e sinaliza o aviso único à UI via `restore_outcome_pending_notice`.
    - **Inválido**: remove `<db>.restore-pending`, mantém o banco atual intacto, registra aviso no log e sinaliza o descarte com motivo tipado à UI via `restore_outcome_pending_notice`.

### 4. Regras de validação de backup (`store-sqlite`, somente leitura)
Toda inspeção abre o arquivo com `read_only(true)` e `create_if_missing(false)` e verifica, em ordem:
1. Arquivo existente e cabeçalho/abertura SQLite válidos → senão `CoreError::Validation` com motivo tipado `not_sqlite`.
2. `PRAGMA integrity_check` retorna exatamente `"ok"` → senão `corrupt`.
3. `PRAGMA foreign_key_check` retorna conjunto vazio → senão `corrupt`.
4. Tabela `_sqlx_migrations` presente com pelo menos 1 migração aplicada → senão `foreign_schema`.
5. Versão máxima aplicada no arquivo ≤ versão máxima embutida no app (`CURRENT_MAX_MIGRATION`) → se maior, `newer_than_app`.
6. Checksums das migrações aplicadas (≤ versão do arquivo) idênticos aos checksums embutidos pelo `sqlx::migrate!("./migrations")` → se divergirem, `foreign_schema`.
7. Tabelas obrigatórias presentes conforme a versão do arquivo (`v1`: `student`, `setting`, `audit_log`; `v2+`: `student_progress`, `session`, `block_result`, `attempt`; `v3+`: `worksheet`) → senão `missing_tables`.

### 5. Empacotamento Windows (NSIS, MSI e WebView2)
- **Instalador principal**: NSIS (`Degrau_0.7.0_x64-setup.exe`), configurado com `installMode: "currentUser"` (instala em `%LOCALAPPDATA%\Degrau` sem exigir privilégios de administrador), idioma `PortugueseBR`, atalho no Menu Iniciar e opção de atalho na Área de Trabalho.
- **Instalador alternativo mantido**: MSI via WiX (`Degrau_0.7.0_x64_pt-BR.msi`) com `language: "pt-BR"`.
- **WebView2 (`embedBootstrapper`)**:
  - **Trade-off**: embutir o bootstrapper adiciona ~1,8 MiB ao instalador e garante suporte amplo sem inflar o pacote para ~130+ MiB. No Windows 10/11 atualizado, o Microsoft Edge WebView2 já vem pré-instalado no sistema e **nenhuma conexão com a internet é usada** na instalação nem na execução. Somente em máquinas sem WebView2 instalado o bootstrapper precisará de acesso à rede durante a instalação para baixar o runtime da Microsoft.
  - **Variante sem rede na instalação (`offlineInstaller`, documentação apenas)**: para ambientes sem nenhum acesso à rede nem WebView2 pré-instalado, basta alterar temporariamente `bundle.windows.webviewInstallMode.type` em `src-tauri/tauri.conf.json` de `"embedBootstrapper"` para `"offlineInstaller"` (mantendo `"silent": true`) e executar `pnpm tauri build`. O Tauri embutirá o instalador completo do WebView2 (~127 MiB extras), permitindo instalação em máquinas totalmente isoladas.
- **Preservação de dados**:
  - A desinstalação padrão **não apaga** `%APPDATA%\com.degrau.desktop\` (banco SQLite e logs do usuário permanecem preservados; a remoção de AppData no NSIS só ocorre se explicitamente solicitada pelo usuário ou flag `/DELETEAPPDATA`, e nunca por padrão).
  - Atualizar instalando uma versão igual ou superior por cima preserva integralmente o banco local e executa automaticamente migrações pendentes no próximo boot.

## Consequências

- **Positivas**: backups consistentes mesmo sob WAL ativo; zero exposição de filesystem ao WebView; zero dependência nova; restauração imune a travamento de arquivo aberto no Windows ou conflito com instância única; validação forte que protege contra arquivos corrompidos, estrangeiros ou de versões futuras.
- **Trade-offs aceitos**: o usuário precisa reabrir o Degrau manualmente após confirmar a restauração; o arquivo de backup não é criptografado nesta fase; máquinas antigas sem WebView2 precisam do runtime instalado previamente ou de um build com `offlineInstaller`.
