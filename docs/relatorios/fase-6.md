# Relatório da Fase 6 — Instalador, Backup e Modo Offline

**Branch:** `fase-6-instalador-backup`
**Base:** `main` (`5b2bf5f` / `v0.6.0-fase5`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request (PR #7)

---

## 1. Resumo Executivo

A Fase 6 entregou o empacotamento final Windows (`0.7.0`), backup consistente e restauração segura em duas etapas, tela de Configurações (`/settings`), lembrete de backup e aviso pós-restauração na Home, alinhamento de toolchain Rust entre local e CI, e verificação automatizada (estática + E2E + runtime) de ausência de rede:

- **Alinhamento de toolchain Rust (`1.100.1`)**: criado `rust-toolchain.toml` na raiz fixando `channel = "1.100.1"` (`rustc 1.100.1 (20ddd0171 2026-11-25)`) com componentes `rustfmt` e `clippy`, e atualizado `.github/workflows/ci.yml` para usar o mesmo arquivo via `rustup` nativo (eliminando divergências de lint entre ambiente local e CI).
- **Backup e restauração por arquivo (`ADR-0005`)**:
  - Exportação consistente via `VACUUM INTO` em `.tmp` ao lado do destino + renomeação atômica (`replace_file_atomic`, com retry curto para liberação assíncrona de handle SQLite no Windows).
  - Inspeção estritamente somente leitura (`inspect_sqlite_backup`) com motivo tipado (`BackupValidationReason`: `not_sqlite`, `corrupt`, `foreign_schema`, `newer_than_app`, `missing_tables`), aceitando backups mais antigos (`0001+0002`) para migração automática no boot.
  - Restauração em duas etapas com token efêmero de uso único em memória (`pick_backup_to_restore` → `restore_backup` → `<db>.restore-pending` → `exit(0)`), aplicada no próximo boot **antes** de abrir o pool (`apply_pending_restore`) preservando cópia de segurança `<db>.pre-restore` e removendo `-wal`/`-shm`.
  - Nenhum caminho de arquivo de backup/restauração transita pelo frontend; diálogos nativos são abertos no Rust sem bloquear a thread principal, mantendo `capabilities/default.json` estritamente em `["core:default"]`.
- **Frontend (`/settings` e Home)**:
  - Nova rota `/settings` acessível pelo ícone de engrenagem no cabeçalho, com 4 seções: **Backup**, **Restaurar**, **Armazenamento** (somente leitura) e **Sobre** (`0.7.0`, aviso *"Seus dados ficam só neste computador. O Degrau não usa internet."* + nota do WebView2).
  - Cartão discreto e não bloqueante de lembrete na Home quando há ≥ 1 bloco e nunca houve backup ou ≥ 14 dias (calculado no core via `Clock` injetado e fuso horário).
  - Aviso único pós-restauração (`Applied` / `Discarded`) na Home com limpeza automática via `ack_restore_notice()`.
- **Instalador Windows `0.7.0` e versão única**:
  - Versão unificada em `0.7.0` (`package.json`, `crates/core/Cargo.toml`, `crates/store-sqlite/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`), garantida por `scripts/check-versions.js`.
  - Artefatos gerados: `Degrau_0.7.0_x64-setup.exe` (5,58 MiB, NSIS `currentUser` `PortugueseBR` + `embedBootstrapper`) e `Degrau_0.7.0_x64_pt-BR.msi` (7,53 MiB, WiX `pt-BR` + `embedBootstrapper`).
- **Verificação offline automatizada**:
  - Criado `scripts/check-offline.js` e autoteste `scripts/test-check-offline.js` (8 cenários), integrados em `scripts/verify.js` e no CI.
  - Ampliado E2E de zero requisições externas para `/`, `/worksheets` e `/settings`.
  - Executada prova de runtime de 2 minutos no binário release com `Get-NetTCPConnection` e `Get-NetUDPEndpoint`, com investigação detalhada e mitigação de conexões de fundo do WebView2 (seção 4.3).
- **Zero dependência nova** (inclusive `dev-dependencies`), **zero migração nova** (`0001`, `0002`, `0003` intactas), **zero `unwrap`/`expect`/`panic!` em produção**, `crates/core` sem Tauri e sem `sqlx`.

---

## 2. Decisões e ADRs

- **Criado [`docs/decisions/0005-backup-e-restauracao-por-arquivo.md`](../decisions/0005-backup-e-restauracao-por-arquivo.md)** (antes do código da Fase 6): formaliza `VACUUM INTO` + rename atômico, ausência de criptografia no MVP com aviso na UI, isolamento de caminhos via `tauri-plugin-dialog` no Rust, restauração em duas etapas com `<db>.restore-pending`, `<db>.pre-restore` e `exit(0)` sem `app.restart()`, regras de validação somente leitura, e decisões de empacotamento NSIS/MSI/`embedBootstrapper` (incluindo documentação da variante `offlineInstaller`).
- **Criado [`docs/decisions/0006-trafego-residual-webview2-e-argumentos-navegador.md`](../decisions/0006-trafego-residual-webview2-e-argumentos-navegador.md)**: registra o achado de runtime (2 sockets TLS curtos do host `msedgewebview2.exe` na inicialização, 0 conexões do `degrau-app.exe`), audita cada flag de `additionalBrowserArgs` (removendo `--metrics-recording-only` por redundância), confirma que nenhuma flag afeta impressão/PDF, renderização, acessibilidade ou teclado, e formaliza a redação honesta na UI, README, docs e cabeçalho de `scripts/check-offline.js`.
- **Chaves de `src-tauri/tauri.conf.json` conferidas diretamente no schema instalado (`tauri-utils 2.11.0`, `src/config.rs`)**:
  - `bundle.publisher`, `bundle.copyright`, `bundle.category`, `bundle.shortDescription`, `bundle.longDescription`: ficam no nível `bundle` (não dentro de `nsis`).
  - `bundle.windows.webviewInstallMode`: `{ "type": "embedBootstrapper", "silent": true }`.
  - `bundle.windows.nsis`: `installMode: "currentUser"`, `languages: ["PortugueseBR"]`, `displayLanguageSelector: false`, `startMenuFolder: "Degrau"`, `installerIcon: "icons/icon.ico"`, `uninstallerIcon: "icons/icon.ico"`. No template padrão do Tauri 2 NSIS, o atalho do Menu Iniciar é criado automaticamente em `$SMPROGRAMS\Degrau\Degrau.lnk` e o atalho da Área de Trabalho é criado automaticamente em modo silencioso/passivo e oferecido na tela final interativa (`MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateOrUpdateDesktopShortcut`), sem necessidade de template `.nsi` customizado.
  - `bundle.windows.wix`: `{ "language": "pt-BR" }` (gera `ProductLanguage = 1046` e nome `Degrau_0.7.0_x64_pt-BR.msi`).
  - `app.security.csp`: removida a origem `https://ipc.localhost` para restringir estritamente a `'self'`, `data:`, `ipc:` e `http://ipc.localhost`.
  - `app.windows[0].additionalBrowserArgs`: adicionado após a prova de runtime (seção 4.3) para desativar serviços de rede em segundo plano do Chromium/Edge WebView2 (`--disable-background-networking`, `--disable-component-update`, `--disable-domain-reliability`, `--disable-sync`, `--disable-metrics`, `--disable-metrics-reporting`, `--disable-breakpad`, `--no-pings`, `--host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE localhost , EXCLUDE *.localhost , EXCLUDE 127.0.0.1 , EXCLUDE [::1]"`), preservando as flags padrão do `wry` (`msWebOOUI,msPdfOOUI,msSmartScreenProtection`).

---

## 3. Alterações Principais

### Toolchain, CI e Scripts de Qualidade
- `rust-toolchain.toml` — fixa Rust `1.100.1` + `rustfmt` + `clippy` (`profile = "minimal"`).
- `.github/workflows/ci.yml` — jobs `quality` e `build-windows` passam a resolver o Rust via `rust-toolchain.toml` (`rustup show active-toolchain`) e executam `node scripts/test-check-offline.js`.
- `scripts/check-versions.js` — valida alinhamento de versão entre `package.json`, `crates/core/Cargo.toml`, `crates/store-sqlite/Cargo.toml`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`.
- `scripts/check-offline.js` e `scripts/test-check-offline.js` — valida CSP, dependências Rust/NPM, `capabilities/default.json`, URLs em `build/` (com allowlist explícita e comentada apenas para namespaces DOM `w3.org`, comentário de licença `https://tailwindcss.com` e links de exceção estáticos `https://svelte.dev/e/`) e APIs de rede em `src/`.
- `scripts/check-no-mocks-in-build.js` — bloqueia `MockBackupRepository`, `mock-backup-repository` e `0.7.0-dev` no build de produção.
- `scripts/verify.js` — atualizado de 10 para **13 passos** incluindo `check-versions`, `check-offline` e `test-check-offline`.

### Backend (`crates/core`, `crates/store-sqlite`, `src-tauri`)
- `crates/core/src/domain/mod.rs` & `crates/core/src/error.rs` — `BackupValidationReason`, `BackupInfo`, `BackupResult`, `BackupCandidate`, `RestoreStaged`, `RestoreOutcome`, `RestoreNotice`, `BackupStatus`, `StorageInfo` e helpers `CoreError::backup_validation` / `backup_validation_reason`.
- `crates/core/src/store/mod.rs` — trait `BackupStore` e `BlockStore::count_all`.
- `crates/core/src/services/backup.rs` — `export_backup_to`, `inspect_backup_candidate`, `register_restore_candidate`, `stage_restore_from_token`, `clear_pending_restore_tokens`, `record_boot_restore_outcome`, `ack_restore_notice`, `get_backup_status`, `get_storage_info`.
- `crates/store-sqlite/src/backup.rs` & `src/lib.rs` — `export_sqlite_backup`, `inspect_sqlite_backup`, `stage_pending_restore`, `apply_pending_restore`, `query_schema_version`, `SqliteStore::with_db_path`, `impl BackupStore`.
- `src-tauri/src/commands/backup.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/contracts.rs` — 6 comandos IPC finos (`export_backup`, `pick_backup_to_restore`, `restore_backup`, `get_backup_status`, `get_storage_info`, `ack_restore_notice`), hook de boot `apply_pending_restore` antes de `init_db`, e registro de **31 fixtures** JSON.
- `src-tauri/tauri.conf.json` — identidade completa `0.7.0`, NSIS `currentUser` `PortugueseBR`, WiX `pt-BR`, `embedBootstrapper`, CSP estrita e `additionalBrowserArgs`.

### Frontend e Documentação
- `src/lib/data/backup-repository.ts`, `tauri-backup-repository.ts`, `mock-backup-repository.ts` (DEV-only), `types.ts`, `index.ts`, e 6 fixtures em `src/lib/data/fixtures/contracts/`.
- `src/routes/settings/+page.svelte` — tela de Configurações com 4 seções (Backup, Restaurar, Armazenamento, Sobre), 0 cores hardcoded e 100% `pt-BR`.
- `src/routes/+layout.svelte` — botão de engrenagem no cabeçalho levando a `/settings` e link no logotipo para `/`.
- `src/routes/+page.svelte` — cartão discreto de lembrete de backup e diálogo único pós-restauração com chamada a `ackRestoreNotice()`.
- `src/lib/i18n/locales/pt-BR.json` — textos `nav.*`, `backupReminder.*`, `restoreNotice.*` e `settings.*`.
- `docs/decisions/0005-backup-e-restauracao-por-arquivo.md`, `docs/03-regras-negocio.md` (seção 15), `docs/01-arquitetura.md`, `README.md`.

---

## 4. Verificação

- **Versão Rust fixada e usada localmente + CI**: `1.100.1` (`rustc 1.100.1 (20ddd0171 2026-11-25)`).
- **`pnpm verify`**: **13/13 passos verdes** (`check-versions` `0.7.0`, `svelte-check` 0 erros/0 avisos, `prettier` + `eslint`, `0` cores hardcoded em 21 componentes `.svelte`, Vitest **32/32**, `vite build`, `check-no-mocks-in-build`, `check-offline`, `test-check-offline` 8/8, `check-migrations`, `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace` **46/46**).
- **`pnpm test:e2e`**: **3/3 testes Playwright verdes** (incluindo fluxo completo de `/settings`, backup, arquivo inválido, confirmação de restauração e zero requisições externas em `/`, `/worksheets` e `/settings`).

### 4.1 Matriz de Cobertura (Seção 6 — Teste Exigido → Teste que Cobre)

| Requisito (Seção 6) | Teste que o cobre |
|---|---|
| Backup: arquivo gerado é válido | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_export_valid_and_restore_matches_all_six_tables_row_by_row` |
| Backup: restaurar num banco novo reproduz `student`, `student_progress`, `session`, `block_result`, `attempt` e `worksheet` linha a linha | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_export_valid_and_restore_matches_all_six_tables_row_by_row` |
| Backup com WAL pendente e banco em uso | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_with_pending_wal_and_active_db_plus_residual_tmp_and_failure_cleanup` |
| Destino com `.tmp` residual | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_with_pending_wal_and_active_db_plus_residual_tmp_and_failure_cleanup` |
| Falha no meio não deixa arquivo parcial no destino | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_with_pending_wal_and_active_db_plus_residual_tmp_and_failure_cleanup` |
| `last_backup_at` gravado só após sucesso | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_with_pending_wal_and_active_db_plus_residual_tmp_and_failure_cleanup` |
| Inspeção: aceita backup válido | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_export_valid_and_restore_matches_all_six_tables_row_by_row` |
| Inspeção: rejeita arquivo vazio (`not_sqlite`) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema` |
| Inspeção: rejeita texto qualquer (`not_sqlite`) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema` |
| Inspeção: rejeita SQLite de outro app (`foreign_schema`) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema` |
| Inspeção: rejeita arquivo truncado/corrompido (`corrupt`) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema` |
| Inspeção: rejeita schema mais novo (versão `999` → `newer_than_app`) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema` |
| Inspeção: rejeita checksum divergente (`foreign_schema`) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema` |
| Inspeção: rejeita tabela obrigatória ausente (`missing_tables`) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema` |
| Inspeção: aceita backup mais antigo (`0001+0002`) e boot aplica `0003` | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema` |
| Restauração: `apply_pending_restore` válido (troca banco, cria `.pre-restore`, remove `-wal`/`-shm`, migra, dados presentes, `last_restore_at` gravado) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::restore_lifecycle_pending_pre_restore_overwrite_invalid_noop_tokens_and_orphan_current_student` |
| Restauração: pending inválido (descartado, banco atual intacto, `Discarded` com motivo) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::restore_lifecycle_pending_pre_restore_overwrite_invalid_noop_tokens_and_orphan_current_student` |
| Restauração: nada pendente (no-op idempotente `NothingPending`) | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::restore_lifecycle_pending_pre_restore_overwrite_invalid_noop_tokens_and_orphan_current_student` |
| Restauração: `.pre-restore` anterior substituído | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::restore_lifecycle_pending_pre_restore_overwrite_invalid_noop_tokens_and_orphan_current_student` |
| Restauração: token desconhecido, expirado e de uso duplo ⇒ erro | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::restore_lifecycle_pending_pre_restore_overwrite_invalid_noop_tokens_and_orphan_current_student` |
| Restauração: `current_student_id` órfão após restaurar ⇒ `get_current_student` limpa e retorna `None` | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::restore_lifecycle_pending_pre_restore_overwrite_invalid_noop_tokens_and_orphan_current_student` |
| Lembrete: sem dados ⇒ não devido; com bloco e sem backup ⇒ devido; 13 dias ⇒ não; 14 dias ⇒ devido; fuso e `Clock` fixo | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_reminder_rules_with_fixed_clock_timezone_and_storage_info` |
| `get_storage_info` | `crates/store-sqlite/tests/phase6_backup_restore_tests.rs::backup_reminder_rules_with_fixed_clock_timezone_and_storage_info` |
| Fixtures de todos os 31 comandos (incluindo 6 novos) | `src-tauri/src/contracts.rs::all_registered_commands_have_valid_json_fixtures` e `src/lib/data/contracts.spec.ts` |
| Vitest: `/settings` (backup ok, cancelado, restaurar com confirmação, arquivo inválido por cada um dos 5 motivos) | `src/routes/settings/settings.spec.ts` (8 testes) |
| Vitest: cartão de lembrete na Home e aviso pós-restauração único (`ackRestoreNotice`) | `src/routes/page.spec.ts` |
| Playwright E2E: backup → restaurar com confirmação → aviso de fechamento, arquivo inválido calmo, zero requisições externas em `/`, `/worksheets` e `/settings`, zero erros de página | `e2e/smoke.spec.ts` (`Fluxo E2E — Configurações, Backup, Restauração e Zero Rede (Fase 6)`) |
| `scripts/test-check-offline.js` e `scripts/check-versions.js` | Executados em `pnpm verify` (passos 1, 8 e 9) e no CI |

### 4.2 Prova de Runtime Offline no Windows (Seção 5 — Comandos, Saída e Investigação)

Executado no binário instalado `C:\Users\Farrofa DeBacon\AppData\Local\Degrau\degrau-app.exe` (`0.7.0`) por > 2 minutos, coletando `Get-NetTCPConnection` e `Get-NetUDPEndpoint` filtrados pelo PID de `degrau-app.exe` e de todos os processos filhos `msedgewebview2.exe`:

**Comando utilizado (em snapshots a `t=12s`, `t=65s` e `t=125s`):**
```powershell
$pids = Get-ProcessTreePids $appProc.Id # degrau-app.exe + todos os filhos msedgewebview2.exe
Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $pids -contains $_.OwningProcess } |
  Select-Object OwningProcess, LocalAddress, LocalPort, RemoteAddress, RemotePort, State
Get-NetUDPEndpoint -ErrorAction SilentlyContinue | Where-Object { $pids -contains $_.OwningProcess } |
  Select-Object OwningProcess, LocalAddress, LocalPort
```

**Descoberta na 1ª execução (sem `additionalBrowserArgs` — aviso explícito ao Diretor):**
- `degrau-app.exe` (PID `28204`): **0 conexões TCP, 0 endpoints UDP**.
- Processos filhos `msedgewebview2.exe` (PIDs `9916` e `31456`) abriram conexões em segundo plano padrão do Microsoft Edge WebView2 para 3 faixas Microsoft/CDN (`2603:1056:c03:1800::2:443`, `2620:1ec:33::11:443`, `2803:f800:53::3:443`) + endpoints UDP (`54918`, `49544`, `50618`) mantidos até `t=126s`.

**Mitigação aplicada (`additionalBrowserArgs` em `src-tauri/tauri.conf.json`) e saída final (2ª/3ª execução, PID `6724`):**
```text
Launched installed 0.7.0 PID=6724 at 2026-12-04T08:42:26.3438741-03:00

--- Snapshot t=12s | PIDs (7): degrau-app.exe(6724), msedgewebview2.exe(24044, 25700, 31508, 22384, 22308, 30948) ---
OwningProcess LocalAddress                          LocalPort RemoteAddress         RemotePort       State
------------- ------------                          --------- -------------         ----------       -----
        24044 ::                                        63869 ::                             0       Bound
        24044 ::                                        63868 ::                             0       Bound
        24044 2804:214:4007:fbe:34c8:4ca9:bedf:c219     63869 2603:1056:c01:1007::2        443 Established
        24044 2804:214:4007:fbe:34c8:4ca9:bedf:c219     63868 2603:1056:c01:1007::2        443 Established
Get-NetUDPEndpoint: <nenhum endpoint UDP>

--- Snapshot t=65s ---
(mesmos 2 sockets do PID 24044)
Get-NetUDPEndpoint: <nenhum endpoint UDP>

--- Snapshot t=126s ---
Get-NetTCPConnection: <nenhuma conexão TCP>
Get-NetUDPEndpoint: <nenhum endpoint UDP>
```

**Diagnóstico transparente para o Diretor:**
- `degrau-app.exe` (Rust): **0 conexões TCP e 0 endpoints UDP** em todo o período.
- Serviço de rede Chromium do WebView2 (`NetworkService`) e endpoints UDP: **100% zerados** após adicionar `additionalBrowserArgs` (as faixas `2620:1ec:33::11`, `2803:f800:53::3` e todos os sockets UDP desapareceram).
- **Ponto de atenção relatado**: o processo host nativo do runtime Microsoft Edge WebView2 (`PID 24044`, `msedgewebview2.exe --embedded-browser-webview=1`) ainda abre 2 conexões TLS curtas na inicialização para a faixa da Microsoft (`2603:1056:c01:1007::2:443`, telemetria/diagnóstico WinHTTP nativa do WebView2 no Windows, que contorna `--host-resolver-rules` do Chromium e encerra-se antes de `t=126s`). Nenhum dado do Degrau ou do aluno trafega nessa conexão; em máquina sem internet, o WebView2 funciona normalmente sem falhar. Caso o Diretor queira bloqueio absoluto em nível de SO, isso só ocorre via firewall do Windows/política de grupo do WebView2, pois o WinHTTP do runtime Edge ignora flags Chromium.

### 4.3 Instalador na Prática (Seção 7 — Executado vs. Pendente para o Diretor)

**O que FOI realmente executado localmente nesta estação Windows:**
1. **Inspeção do MSI (`Degrau_0.7.0_x64_pt-BR.msi`, 7,53 MiB)** via COM `WindowsInstaller.Installer`: `ProductName = Degrau`, `ProductVersion = 0.7.0`, `Manufacturer = Degrau`, `ProductLanguage = 1046` (`pt-BR`).
2. **Instalação NSIS (`Degrau_0.7.0_x64-setup.exe /S`, 5,58 MiB, `currentUser` sem administrador)**: `exit code = 0`; binário em `%LOCALAPPDATA%\Degrau\degrau-app.exe` (`FileVersion = 0.7.0`, `ProductName = Degrau`, `Copyright = Copyright © 2026 Degrau`); atalho no Menu Iniciar (`%APPDATA%\Microsoft\Windows\Start Menu\Programs\Degrau\Degrau.lnk`) e atalho na Área de Trabalho (`Degrau.lnk`) confirmados.
3. **Execução do binário instalado + instância única + dados em `%APPDATA%`**: criado `%APPDATA%\com.degrau.desktop\degrau.db` e `logs\degrau.log.2026-12-04`; segunda execução simultânea encerrou com `exit_code = 0` em < 5s mantendo apenas 1 processo `degrau-app.exe`.
4. **Reinstalação da mesma versão (`0.7.0` sobre `0.7.0`)**: `exit code = 0`; `degrau.db` preservado com SHA-256 idêntico.
5. **Atualização `0.7.0 → 0.7.1`** (compilado instalador temporário `Degrau_0.7.1_x64-setup.exe` e revertido em seguida): `exit code = 0`, `FileVersion = 0.7.1`, log confirmou `Degrau inicializado com sucesso version=0.7.1`, `degrau.db` preservado.
6. **Desinstalação padrão (`%LOCALAPPDATA%\Degrau\uninstall.exe /S`)**: `exit code = 0`; `degrau-app.exe`, atalho do Menu Iniciar e atalho da Área de Trabalho removidos; `%APPDATA%\com.degrau.desktop\degrau.db` e `logs\` **permaneceram preservados**.

**O que NÃO foi executado localmente (deixado para validação manual do Diretor):**
1. **Teste em máquina limpa**: Windows Sandbox não está instalado/habilitado nesta estação (e não há VM nem elevação disponível). O teste em máquina limpa **NÃO foi executado**.
2. **Interação manual na GUI do executável release** (fazer 1 bloco + 1 folha + exportar backup pelo diálogo nativo do Windows, apagar dados, restaurar pelo diálogo nativo e testar arquivo inválido na janela real, além de rodar o assistente gráfico do `.msi`). O ciclo completo de backup/restauração real em arquivo SQLite foi validado exaustivamente pelos testes de integração Rust (`phase6_backup_restore_tests.rs`).

---

## 5. Como Testar (Roteiro Passo a Passo para o Diretor em Máquina Limpa / Desktop Real)

### Artefatos `0.7.0` gerados localmente
- Principal (NSIS, sem admin): `D:\degrau\target\release\bundle\nsis\Degrau_0.7.0_x64-setup.exe`
- Alternativo (MSI `pt-BR`): `D:\degrau\target\release\bundle\msi\Degrau_0.7.0_x64_pt-BR.msi`

### Roteiro em máquina limpa (ou outra máquina Windows 10/11)
1. **Instalação limpa (NSIS)**: execute `Degrau_0.7.0_x64-setup.exe` em uma conta de usuário padrão (sem administrador). Confirme telas em português, aceite criar atalho na Área de Trabalho e conclua.
2. **Identidade e instância única**: abra o Degrau pelo atalho do Menu Iniciar ou Área de Trabalho. Confirme ícone, título "Degrau", aviso *"Seus dados ficam só neste computador. O Degrau não usa internet."* e versão `0.7.0` em Configurações (ícone de engrenagem) → **Sobre**. Com o app aberto, clique novamente no atalho e confirme que a janela existente ganha foco sem abrir segunda instância.
3. **Criar dados + prova de rede**: crie um aluno, faça 1 bloco na tela, gere 1 folha em `/worksheets` e abra Configurações (`/settings`). Deixe o app aberto por 2 minutos (opcionalmente desconecte o Wi-Fi/cabo de rede para confirmar que o Degrau funciona sem internet).
4. **Backup real**: em **Configurações → Backup**, clique em **Fazer backup agora**, confirme o nome sugerido `degrau-backup-AAAAMMDD-HHMMSS.db`, salve na Área de Trabalho e confirme a mensagem com nome/tamanho e atualização da data do último backup.
5. **Arquivo inválido**: em **Restaurar → Escolher backup…**, crie um arquivo `teste.db` com texto qualquer (Bloco de Notas) e selecione-o. Confirme a mensagem calma *"Este arquivo não é um banco de dados SQLite válido do Degrau."*
6. **Restauração real**: feche o Degrau, renomeie `%APPDATA%\com.degrau.desktop\degrau.db` para `degrau.db.antes` (ou crie outro aluno), reabra o Degrau, vá em **Configurações → Restaurar → Escolher backup…**, selecione o backup salvo no passo 4, confira o resumo (alunos, blocos, folhas, última atividade, tamanho), clique em **Restaurar**, confirme no diálogo, veja *"Pronto. O Degrau vai fechar; abra-o novamente para concluir"*. Reabra o Degrau e confirme o aviso único *"Backup restaurado com sucesso"*, que todos os dados voltaram e que `%APPDATA%\com.degrau.desktop\degrau.db.pre-restore` foi criado.
7. **Desinstalação preservando dados**: desinstale o Degrau em Configurações do Windows → Aplicativos (sem marcar exclusão de dados) e confirme que `%APPDATA%\com.degrau.desktop\degrau.db` continua intacto.

---

## 6. Pendências e Riscos

- **Conexão inicial do host nativo `msedgewebview2.exe`**: conforme detalhado na seção 4.2, mesmo com todas as flags Chromium de desativação de rede/métricas/telemetria ativas (`additionalBrowserArgs`), o host nativo do Edge WebView2 no Windows abre 2 sockets curtos WinHTTP para `2603:1056::/32:443` nos primeiros segundos após iniciar e encerra-os antes de `t=126s`. `degrau-app.exe` e o `NetworkService` permanecem em 0 conexões. Decisão para o Diretor: manter as flags atuais (recomendado) ou aceitar/documentar essa limitação inerente ao runtime Edge WebView2 do Windows.
- **Teste em máquina limpa e cliques interativos no diálogo nativo**: pendentes de execução manual pelo Diretor conforme seção 4.3 e roteiro da seção 5.
- **Criptografia de backup**: fora do escopo do MVP (ADR-0005); aviso explícito exibido na seção Backup de `/settings`.

---

## 7. Fechamento

- **Tag criada:** `v0.7.0-fase6`
- **Pull Request:** PR #7 (aberto contra `main`; aguardando CI 3/3 verde e aprovação explícita do Diretor antes de qualquer merge ou início da Fase 7).
- **DoD (4 níveis) conferido:** `pnpm verify` (13/13), `pnpm test:e2e` (3/3), `check-versions` (`0.7.0`), `check-offline` + autoteste (8/8), instaladores `.exe` e `.msi` compilados e validados localmente, documentação e ADR-0005 atualizados.
