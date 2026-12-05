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

## 6. Pendências, Riscos e Validações Não Executadas

- **Instaladores `0.9.0` finais (NSIS e MSI) com SHA-256**: conforme o fluxo do projeto, os instaladores finais `0.9.0` são gerados a partir da `main` **após** a aprovação e merge do PR #9.
- **Upgrade encadeado (`0.7.0 → 0.8.0 → 0.9.0`) em máquina Windows**: **não foi executado** neste ambiente automatizado para não sobrescrever o ambiente do usuário nem alterar `%APPDATA%\com.degrau.desktop\degrau.db`. Como não houve novas migrações SQLite desde `0003_worksheets.sql` (Fase 5) e o instalador NSIS mantém `installMode: currentUser` sem apagar `%APPDATA%`, o upgrade preserva os dados; a confirmação interativa do instalador encadeado fica registrada para validação manual do Diretor.
- **Validação interativa no WebView2 real** (cliques nos diálogos nativos, clipboard real do Windows e impressão em PDF/papel): fica para o teste manual do Diretor.

---

## 7. Fechamento

- **Tag criada:** `v0.9.0-fase8` (no commit final da branch `fase-8-preparacao-uso-real`).
- **DoD (4 níveis) conferido:**
  - Nível 1: core sem Tauri/sqlx, zero dependências novas, zero migrações novas, zero `unwrap`/`expect`/`panic!` em produção, capabilities em `["core:default"]`.
  - Nível 2: `pnpm verify` 13/13 verde, `pnpm test:e2e` 5/5 verde, `pnpm tauri build --no-bundle` verde.
  - Nível 3: 47 fixtures sincronizadas, `docs/02-modelo-dados.md`, `docs/03-regras-negocio.md`, `docs/teste-real.md`, `docs/feedback-teste-real.md` e `README.md` atualizados.
  - Nível 4: PR #9 aberto contra `main` aguardando CI 3/3 verde e aprovação explícita do Diretor antes do merge e da geração dos instaladores `0.9.0` finais.
