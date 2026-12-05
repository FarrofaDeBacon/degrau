# Relatório da Fase 8 — Preparação para o Uso Real

**Branch:** `fase-8-preparacao-uso-real`
**Base:** `main` (`c915c4d` / `v0.8.0-fase7`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Entrega completa da **Fase 8 (`0.9.0`)**, preparando o Degrau para 2 semanas de uso diário real com o aluno, sem novas migrações SQLite e sem novas dependências:

- **A) Proteção de ações destrutivas pelo PIN**: quando há um PIN configurado, `archive_student`, `pick_backup_to_restore` e `restore_backup` exigem token válido de sessão do painel (`parent_session_required` se ausente; `parent_session_expired` se inválido/expirado). Sem PIN configurado, mantêm o comportamento livre. `export_backup`, criar/trocar aluno e todas as operações de treino continuam livres. No frontend, o componente reutilizável [`PinUnlockDialog.svelte`](../../src/lib/ui/PinUnlockDialog.svelte) (mesmo `NumericKeypad`, teclado físico e bloqueio progressivo) desbloqueia e retoma a ação sem perder contexto.
- **B) Ritmo por aluno (meta de tempo ajustável pelos pais)**: configuração `student_pace_percent:<student_id>` ∈ `{100, 125, 150, 200}` (padrão `100`) armazenada em `setting`. Implementado `levels::scaled_goal_seconds(stage, tightened, pace_percent)` com teto inteiro exato (`(base * pace).div_ceil(100)`), usado por `evaluate_block_with_pace` em tela (`submit_block`) e papel (`grade_worksheet`), sem alterar nenhuma outra regra de maestria nem reavaliar blocos/folhas anteriores. Comandos `get_student_pace(token, student_id)` e `set_student_pace(token, student_id, percent)` exigem token do painel. Seletor **"Ritmo de tempo"** adicionado ao Painel dos Pais e linha **`Ritmo: <N>%`** adicionada ao relatório imprimível A4.
- **C) Diagnóstico para suporte**: comando `get_support_info()` (sem argumentos) e botão **"Copiar informações para suporte"** em **Configurações → Sobre** (com fallback seguro caso a Clipboard API restrinja escrita). Copia em texto simples apenas versão do app, versão do esquema, sistema operacional, versão do WebView2 (via `tauri::webview_version()`, sem permissão nova), contagens (alunos ativos, blocos, folhas pendentes/corrigidas), data do último backup e pasta de logs — **nunca** nomes de alunos, respostas, PIN, códigos de recuperação ou tokens.
- **D) Pacote de teste real**: criados [`docs/teste-real.md`](../teste-real.md) (roteiro de 14 dias: Semana 1 tela, Semana 2 alternando 2 dias de papel, observação, critérios de validação do MVP, quando ajustar Ritmo e envio semanal) e [`docs/feedback-teste-real.md`](../feedback-teste-real.md) (modelo de registro com gravidade `bloqueante | incômodo | ideia`), ambos linkados no [`README.md`](../../README.md).
- **E) Versão `0.9.0`**: unificada em todos os 5 arquivos verificados por `check-versions.js`, fixtures, mocks e documentação.

---

## 2. Decisões e ADRs

- **Nenhum novo ADR necessário**: nenhuma dependência nova, nenhuma migração nova (`0001`–`0003` congeladas), `src-tauri/capabilities/default.json` mantido em `["core:default"]`, e alteração exclusiva da meta de tempo autorizada expressamente pelo Diretor na Fase 8.
- **Documentação atualizada**:
  - [`docs/02-modelo-dados.md`](../02-modelo-dados.md): adicionada chave `student_pace_percent:<student_id>`.
  - [`docs/03-regras-negocio.md`](../03-regras-negocio.md): atualizada §16 (ações destrutivas protegidas e linha `Ritmo:` no relatório) e adicionada seção `17. Ritmo de Tempo` com tabela exata.
  - [`docs/teste-real.md`](../teste-real.md), [`docs/feedback-teste-real.md`](../feedback-teste-real.md) e [`README.md`](../../README.md).
- **Bug corrigido durante a fase (com teste)**: em ambientes sem permissão explícita na `navigator.clipboard.writeText` (detectado pelo Playwright E2E sobre HTTP local), `copyTextToClipboard` em [`settings/+page.svelte`](../../src/routes/settings/+page.svelte) agora captura a rejeição e executa fallback automático via `<textarea>` + `document.execCommand("copy")`.

---

## 3. Alterações Principais

- **Core (`crates/core`)**:
  - [`crates/core/src/error.rs`](../../crates/core/src/error.rs): `CoreError::parent_session_required()` e `is_parent_session_required()`.
  - [`crates/core/src/levels/mod.rs`](../../crates/core/src/levels/mod.rs): `ALLOWED_PACE_PERCENTS`, `DEFAULT_PACE_PERCENT`, `validate_pace_percent`, `scaled_goal_seconds`.
  - [`crates/core/src/progress/evaluation.rs`](../../crates/core/src/progress/evaluation.rs): `evaluate_block_with_pace` (usado por `submit_block` e `grade_worksheet`; `evaluate_block` delega para `100%`).
  - [`crates/core/src/services/panel.rs`](../../crates/core/src/services/panel.rs): `require_parent_session_if_pin_configured`, `get_student_pace_internal`, `get_student_pace`, `set_student_pace`.
  - [`crates/core/src/services/students.rs`](../../crates/core/src/services/students.rs): `archive_student_authorized` (guarda de PIN quando configurado).
  - [`crates/core/src/services/backup.rs`](../../crates/core/src/services/backup.rs): `register_restore_candidate_authorized`, `stage_restore_from_token_authorized`, `get_support_info`.
  - [`crates/core/src/domain/mod.rs`](../../crates/core/src/domain/mod.rs), [`crates/core/src/store/mod.rs`](../../crates/core/src/store/mod.rs), [`crates/core/src/lib.rs`](../../crates/core/src/lib.rs).
- **SQLite (`crates/store-sqlite`)**:
  - [`crates/store-sqlite/src/reports.rs`](../../crates/store-sqlite/src/reports.rs): `count_worksheets_by_status` (`(pending, graded)`).
- **Tauri IPC (`src-tauri`)**:
  - [`src-tauri/src/commands/students.rs`](../../src-tauri/src/commands/students.rs), [`src-tauri/src/commands/backup.rs`](../../src-tauri/src/commands/backup.rs), [`src-tauri/src/commands/panel.rs`](../../src-tauri/src/commands/panel.rs), [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs), [`src-tauri/src/contracts.rs`](../../src-tauri/src/contracts.rs) (**47 comandos** com 47 fixtures JSON).
- **Frontend (`src/`)**:
  - [`src/lib/ui/PinUnlockDialog.svelte`](../../src/lib/ui/PinUnlockDialog.svelte) (reutilizado na Home e em Configurações).
  - [`src/routes/+page.svelte`](../../src/routes/+page.svelte) (Dialog de PIN ao arquivar aluno).
  - [`src/routes/settings/+page.svelte`](../../src/routes/settings/+page.svelte) (Dialog de PIN ao escolher/restaurar backup + botão **"Copiar informações para suporte"**).
  - [`src/routes/panel/+page.svelte`](../../src/routes/panel/+page.svelte), [`src/routes/panel/report/+page.svelte`](../../src/routes/panel/report/+page.svelte) e [`src/lib/ui/PrintableReportDoc.svelte`](../../src/lib/ui/PrintableReportDoc.svelte) (seletor **"Ritmo de tempo"** e linha **`Ritmo: <N>%`** no relatório A4).
  - Repositórios e tipos atualizados em `src/lib/data/` e i18n em `src/lib/i18n/locales/pt-BR.json`.

---

## 4. Verificação

- **`pnpm verify`**: **PASSOU (13/13)** — alinhamento `0.9.0`, `svelte-check` (0 erros/0 avisos), `prettier` + `eslint` (0 erros/0 avisos), `check-no-hardcoded-colors` (0 cores hardcoded), Vitest (`41/41` em 6 arquivos), `vite build`, `check-no-mocks-in-build`, `check-offline`, `test-check-offline`, `check-migrations`, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` (0 avisos) e `cargo test --workspace` (100% verde).
- **`pnpm test:e2e`**: **PASSOU (5/5)** — fluxos completos das Fases 4, 5, 6, 7 e 8 com zero requisições externas e zero erros de página.
- **Build release `0.9.0`**: `pnpm tauri build --no-bundle` validado com compilação limpa de `target/release/degrau-app.exe`.

### Matriz de Cobertura (Itens A–E -> Teste que cobre)

| Item exigido (Fase 8) | Arquivo / Nome do teste que cobre |
| :--- | :--- |
| A) `archive_student`, `pick_backup_to_restore` e `restore_backup` exigem token quando PIN configurado (sem token => `parent_session_required`, expirado/outra sessão => `parent_session_expired`, válido => sucesso); sem PIN continuam livres; `export_backup`, criar/trocar aluno e treino continuam livres | `crates/store-sqlite/tests/phase8_real_use_tests.rs` :: `destructive_actions_require_pin_when_configured_and_stay_free_without_pin` |
| A) Frontend abre `PinUnlockDialog` ao arquivar aluno com PIN configurado e conclui após desbloqueio | `src/routes/page.spec.ts` :: `abre Dialog de PIN ao arquivar aluno com PIN configurado e conclui arquivamento após desbloquear` e `e2e/smoke.spec.ts` (Fase 8) |
| A) Frontend abre `PinUnlockDialog` ao restaurar backup com PIN configurado e prossegue sem perder contexto | `src/routes/settings/settings.spec.ts` :: `solicita PIN em Dialog ao escolher backup para restaurar quando PIN está configurado e prossegue após desbloqueio` e `e2e/smoke.spec.ts` (Fase 8) |
| B) Tabela completa de metas efetivas: todas as 30 etapas × 4 ritmos × normal/apertada (240 combinações) contra referência independente + exemplos exatos (`12/20/35/10/16/28`) + rejeição de inválidos | `crates/store-sqlite/tests/phase8_real_use_tests.rs` :: `scaled_goal_seconds_exhaustive_table_matches_independent_reference` |
| B) Limiares exatos em 150% (`meta*20 => Advance`, `+1 => Repeat`) em tela e papel, independência por aluno, persistência após reabrir, guarda de token e preservação em backup/restauração | `crates/store-sqlite/tests/phase8_real_use_tests.rs` :: `student_pace_screen_and_paper_thresholds_independence_persistence_auth_and_backup_roundtrip` |
| B) UI do seletor "Ritmo de tempo" no painel e linha `Ritmo: <N>%` no relatório imprimível A4 | `src/routes/panel/panel.spec.ts` (seletor + `PrintableReportDoc`) e `e2e/smoke.spec.ts` (Fase 8) |
| C) `get_support_info()` retorna somente diagnóstico agregado e prova ausência de nomes únicos de alunos, respostas, prompts, PIN, código de recuperação, hashes e tokens | `crates/store-sqlite/tests/phase8_real_use_tests.rs` :: `support_info_contains_only_aggregate_diagnostics_and_never_leaks_pii_or_secrets` |
| C) Botão "Copiar informações para suporte" em Configurações > Sobre copia texto técnico sem dados pessoais | `src/routes/settings/settings.spec.ts` :: `copia informações técnicas para suporte sem dados pessoais pelo botão em Sobre` e `e2e/smoke.spec.ts` (Fase 8) |
| Contratos IPC (47 comandos) e versão única `0.9.0` | `src-tauri/src/contracts.rs`, `src/lib/data/contracts.spec.ts` e `scripts/check-versions.js` |

---

## 5. Como Testar

1. Execute `pnpm verify` e `pnpm test:e2e`.
2. Após aprovação e merge na `main` (quando os instaladores `0.9.0` finais serão gerados a partir da `main`), siga o roteiro completo em [`docs/teste-real.md`](../teste-real.md) e registre observações em [`docs/feedback-teste-real.md`](../feedback-teste-real.md).

---

## 6. Instaladores `0.9.0`, Teste de Atualização `0.7.0 → 0.9.0` e Pendências

### 6.1 Instaladores `0.9.0` gerados a partir da `main` (`2a74547`, CI `47498752312` 3/3 verde)

| Artefato | Caminho | Tamanho | SHA-256 |
| :--- | :--- | ---: | :--- |
| **NSIS (`.exe`)** | `D:\degrau\target\release\bundle\nsis\Degrau_0.9.0_x64-setup.exe` | 6.052.925 bytes | `EFEB42909B07FC987ECF3C3BFD9DCC633E3B994F81AE28EA16065FD6782634D4` |
| **MSI (`.msi`)** | `D:\degrau\target\release\bundle\msi\Degrau_0.9.0_x64_pt-BR.msi` | 8.192.000 bytes | `F1EB191B08E2E9C28B3C72D7CFC012CF3E18F4205504F465F69607BC5D3A986E` |

### 6.2 Teste de atualização `0.7.0 → 0.9.0` (registro real do que foi executado)

- **Estado encontrado na máquina antes do teste:**
  - `C:\Program Files\Degrau\degrau-app.exe` (`ProductVersion = 0.7.0`, instalado via MSI, PID `26296`) encontrava-se em execução com `%APPDATA%\com.degrau.desktop\degrau.db` (180.224 bytes).
  - Para **não** encerrar o aplicativo aberto do usuário nem alterar/sobrescrever o banco real em `%APPDATA%\com.degrau.desktop\`, o teste de instalador foi executado em diretório isolado (`/S /D=...`) e a compatibilidade de migrações foi verificada separadamente.
- **O que FOI executado e saída real dos comandos:**
  1. **Compatibilidade de migrações (`v0.7.0-fase6` → `main` `0.9.0`):**
     ```text
     > git diff --stat v0.7.0-fase6..HEAD -- crates/store-sqlite/migrations/
     (saída vazia — 0 alterações em 0001_init.sql, 0002_progress_and_blocks.sql e 0003_worksheets.sql)
     ```
  2. **Instalação NSIS `0.7.0` seguida de atualização `0.9.0` por cima (diretório isolado, seguida de limpeza):**
     ```text
     TEST_DIR=C:\Users\FARROF~1\AppData\Local\Temp\degrau_nsis_upgrade_ba3e38c0
     INSTALL_070_EXIT=0
     AFTER_070_EXE_VERSION=0.7.0
     AFTER_070_REG_VERSION=0.7.0
     UPGRADE_090_EXIT=0
     AFTER_090_EXE_VERSION=0.9.0
     AFTER_090_REG_VERSION=0.9.0
     CLEANUP_UNINSTALL_EXIT=0
     CLEANUP_HKCU_CLEAN=True
     ```
- **O que NÃO foi executado interativamente (fica para o usuário/Diretor):**
  - Fechar a instância `0.7.0` MSI aberta em `C:\Program Files\Degrau\`, instalar a `0.9.0` por cima com os dados vivos de `%APPDATA%\com.degrau.desktop\degrau.db`, abrir a janela da `0.9.0` e confirmar visualmente os dados preservados e a tela de criação de PIN no Painel dos Pais.
  - **Nota prática de empacotamento Windows:** como a `0.7.0` atual nesta máquina foi instalada via **MSI** (`C:\Program Files\Degrau\`), recomenda-se atualizar com **`Degrau_0.9.0_x64_pt-BR.msi`** (ou desinstalar a `0.7.0` MSI antes de passar para o instalador NSIS por usuário `Degrau_0.9.0_x64-setup.exe`, evitando duas entradas simultâneas; em ambos os casos, os dados em `%APPDATA%\com.degrau.desktop\degrau.db` são preservados).

---

## 7. Fechamento

- **Status:** Mesclada na `main` (`2a74547`, CI `47498752312` 3/3 verde) e pronta para o ciclo de **14 dias de uso real**.
- **Tag criada:** `v0.9.0-fase8` (no commit final da `main`).
- **DoD (4 níveis) conferido:**
  - Nível 1: core sem Tauri/sqlx, zero dependências novas, zero migrações novas, zero `unwrap`/`expect`/`panic!` em produção, capabilities em `["core:default"]`.
  - Nível 2: `pnpm verify` 13/13 verde, `pnpm test:e2e` 5/5 verde, `pnpm tauri build` (NSIS e MSI `0.9.0`) verde.
  - Nível 3: 47 fixtures sincronizadas, `docs/02-modelo-dados.md`, `docs/03-regras-negocio.md`, `docs/teste-real.md`, `docs/feedback-teste-real.md`, `docs/relatorios/fase-8.md` e `README.md` atualizados.
  - Nível 4: PR #9 aprovado e mesclado na `main`, instaladores `0.9.0` gerados com SHA-256 e desenvolvimento pausado aguardando feedback do teste real.
