# Relatório — Resultado do Nivelamento (ADR-0017)

**Branch:** `feat/resultado-nivelamento`
**Base:** `main` (`a949094` / `0.14.0`, sem bump de versão, sem tag, sem instaladores)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Implementação do recurso **"Resultado do nivelamento"** antes do `release/0.15.0`, permitindo aos pais consultar o desempenho por etapa e as contas para rever após corrigir uma folha de nivelamento no papel — sem migração SQLite (`schema_version = 4` intacto), sem dependência nova e preservando integralmente a regra de que nivelamentos não criam `block_result` nem `attempt`.

Entregas principais:

1. **ADR-0017 e Regras de Negócio:** decisão documentada em `docs/decisions/0017-resultado-nivelamento-em-setting.md` e §14.3 de `docs/03-regras-negocio.md` atualizada.
2. **Core Rust (mesma transação, sem duplicar snapshot):**
   - `grade_placement_worksheet` (modos `answers` e `marks`, incluindo `"Parou aqui"`) grava na mesma transação em `setting` sob a chave `placement_grading:<worksheet_id>` um JSON compacto `{ mode, graded_at, items: [{ position, status, given_answer? }] }`, sem duplicar `prompt`, resposta esperada nem `stage_id`.
   - Novo método/comando IPC `get_placement_result(worksheet_id)` junta o snapshot (`worksheet.items_json`) com `setting[placement_grading:<worksheet_id>]` e devolve `PlacementResultDetail` com `stages`, `items`, `placed_stage`, `last_mastered`, `not_done_count` e `details_available`.
   - Folhas corrigidas antes deste recurso (sem chave em `setting`) retornam `details_available = false` e a etapa final a partir da progressão atual.
   - `TrackProgressSummary` (`get_progress`) e `TrackOverviewItem` (`get_student_overview`) passaram a incluir `latest_placement` aditivo com `{ worksheet_id, short_code, graded_at, details_available }`.
3. **Frontend (pt-BR via i18n, tom calmo, sem vermelho agressivo, `FractionText`):**
   - Componente reutilizável `PlacementResultView.svelte` com resumo (`Ponto de partida: etapa N — <nome>`), tabela por etapa (`X de 4`, `dominada`, `para treinar`, `parou aqui`), lista **"Contas para rever"** separando erradas e não feitas (com resposta digitada no modo Digitar), aviso calmo quando `!details_available` e botão **"Imprimir resultado"** em A4 retrato P&B (`@page placementresult`, `margin: 0`, `padding: 15mm`, 1 página).
   - Acessos diretos: botão **"Ver resultado"** em **Ver folhas** (`/worksheets`), botão **"Ver detalhes"** após salvar a correção (`/worksheets/grade`), linha **"Ponto de partida em dd/mm · Ver nivelamento"** na **Home** (`/`, omitida quando `!details_available`), e link **"Ver nivelamento"** no **Painel dos pais** (`/panel` → `/panel/placement`, exigindo token de sessão quando há PIN configurado).

---

## 2. Decisões e ADRs

- **ADR-0017** ([0017-resultado-nivelamento-em-setting.md](../decisions/0017-resultado-nivelamento-em-setting.md)): registra a mudança autorizada pelo Diretor para persistir os resultados detalhados da correção do nivelamento em `setting` (`placement_grading:<worksheet_id>`), sem migração SQLite e sem criar `block_result`/`attempt`.
- **Extensão retrocompatível de `GradeMarkItem`:** adição do campo `#[serde(default)] not_done: bool` para que o modo **Marcar** diferencie questões marcadas como erradas das questões não feitas após **"Parou aqui"** (`not_done: true` sempre conta como incorreta na avaliação e grava `status: "not_done"`).
- **Impressão em 1 página A4:** `@page placementresult` (`size: A4 portrait; margin: 0;`, `padding: 15mm`) com grade de 2 colunas para trilhas com mais de 8 etapas e teto de 24 células de revisão com nota calma de omissão de contas não feitas excedentes, garantindo 1 página A4 exata mesmo em trilhas de 64 questões.

---

## 3. Alterações Principais

- **Documentação:**
  - `docs/decisions/0017-resultado-nivelamento-em-setting.md` (novo)
  - `docs/03-regras-negocio.md` (§14.3 atualizada)
  - `docs/relatorios/resultado-nivelamento.md` (este relatório) e `docs/relatorios/README.md`
- **Rust (`crates/core` e `src-tauri`):**
  - `crates/core/src/domain/mod.rs`: `not_done` em `GradeMarkItem`; `LatestPlacementRef`, `PlacementItemStatus`, `StoredPlacementGradingItem`, `StoredPlacementGrading`, `PlacementStageSummary`, `PlacementResultItem`, `PlacementResultDetail`; `latest_placement` em `TrackProgressSummary` e `TrackOverviewItem`.
  - `crates/core/src/lib.rs`: re-exports dos novos tipos e `placement_grading_setting_key`.
  - `crates/core/src/services/worksheets.rs`: gravação transacional em `setting`, `get_placement_result`, `latest_graded_placement_by_track`.
  - `crates/core/src/services/block.rs` e `crates/core/src/services/reports.rs`: preenchimento de `latest_placement`.
  - `src-tauri/src/commands/worksheets.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/contracts.rs`: comando IPC `get_placement_result` (52º comando registrado) + validação de contrato.
- **Frontend (`src/`):**
  - `src/lib/data/fixtures/contracts/get_placement_result.json` (novo)
  - `src/lib/data/types.ts`, `worksheet-repository.ts`, `tauri-worksheet-repository.ts`, `mock-worksheet-repository.ts`, `mock-backend.ts`, `mock-report-repository.ts`
  - `src/lib/ui/PlacementResultView.svelte` (novo), `src/lib/ui/WorksheetGradeForm.svelte`, `src/lib/ui/index.ts`
  - `src/routes/worksheets/placement-result/+page.svelte` (novo)
  - `src/routes/panel/placement/+page.svelte` (novo)
  - `src/routes/worksheets/+page.svelte`, `src/routes/worksheets/grade/+page.svelte`, `src/routes/+page.svelte`, `src/routes/panel/+page.svelte`
  - `src/app.css`, `src/lib/i18n/locales/pt-BR.json`
- **Testes novos e atualizados:**
  - `crates/store-sqlite/tests/placement_result_tests.rs` (novo — 6 testes de integração)
  - `src/lib/ui/placement-result.spec.ts` (novo — 4 testes Vitest)
  - `e2e/placement-result.spec.ts` (novo — E2E completo com PDF A4 1 página)
  - `src/lib/data/contracts.spec.ts` (atualizado para 52 contratos + fluxo `getPlacementResult`)
  - `src/lib/print/phase14-print.spec.ts` (atualizado para `not_done: true` no modo Marcar)

---

## 4. Matriz de Cobertura (Item → Teste)

| Item do Pedido | Cobertura Automatizada |
| --- | --- |
| 1. ADR-0017 e sem `block_result`/`attempt` | `placement_result_tests::grade_placement_answers_and_marks_with_stop_here_persist_statuses_and_join_snapshot` (valida `COUNT(*) == 0` em `block_result` e `attempt`) |
| 2. Core grava JSON compacto em `setting` na mesma transação nos modos `answers` e `marks` + `"Parou aqui"` sem duplicar snapshot | `placement_result_tests::grade_placement_answers_and_marks_with_stop_here_persist_statuses_and_join_snapshot` + `placement-result.spec.ts` (`WorksheetGradeForm` enviando `not_done: true`) |
| 3. `get_placement_result` junta snapshot + statuses, devolve `stages`, `items`, `placed_stage`, `last_mastered`, `not_done_count` | `placement_result_tests::grade_placement_answers_and_marks_with_stop_here_persist_statuses_and_join_snapshot` + `contracts::tests::all_registered_commands_have_valid_json_fixtures` + `contracts.spec.ts` |
| 3. Folha antiga sem JSON devolve `details_available = false` e etapa final | `placement_result_tests::legacy_graded_placement_without_setting_returns_details_available_false_and_progress_omits_details` + `placement-result.spec.ts` (fallback calmo) |
| 3. Erros tipados (pendente, treino, inexistente, vazio) | `placement_result_tests::get_placement_result_returns_typed_errors_for_invalid_worksheets` |
| 3. DTO isolado (sem dados de outro aluno ou outra folha) e sobrescrita de progresso inalterada | `placement_result_tests::overwrite_progress_unchanged_and_dto_isolation_between_students` |
| 3. Sem texto de resposta do aluno em log (`tracing` e `audit_log`) | `placement_result_tests::student_answer_text_never_appears_in_tracing_logs_or_audit_log` |
| 3. Backup e restauração preservam o JSON em `setting` | `placement_result_tests::backup_and_restore_preserves_placement_grading_json_identically` |
| 4a. Botão **"Ver resultado"** em Ver folhas e **"Ver detalhes"** após corrigir | `e2e/placement-result.spec.ts` |
| 4b. Tabela por etapa (`dominada`, `para treinar` sem vermelho, `parou aqui`), **"Contas para rever"** (`wrong` vs `not_done`, `FractionText`) e impressão A4 1 página (`@page placementresult`, `margin: 0`) | `src/lib/ui/placement-result.spec.ts` + `e2e/placement-result.spec.ts` (MediaBox A4, 1 página exata) |
| 4c. Home com `"Ponto de partida em dd/mm"` + link `"Ver nivelamento"` (omitido se `!details_available`) | `e2e/placement-result.spec.ts` + `placement_result_tests::legacy_graded_placement_without_setting_returns_details_available_false_and_progress_omits_details` |
| 4d. Painel dos pais com link `"Ver nivelamento"` exigindo token quando há PIN | `e2e/placement-result.spec.ts` (acesso desbloqueado + estado bloqueado após `panel-lock-btn`) |
| 5. Zero requisições externas e zero erros de página | `e2e/placement-result.spec.ts` |

---

## 5. Verificação

- `pnpm verify`: **14/14 verde** (versão `0.14.0`, zero cores fixas, `schema_version = 4`, offline estático, lint, `svelte-check`, Vitest, `cargo fmt`, `cargo clippy`, `cargo test --workspace`).
- `pnpm test:e2e`: **100% verde** (incluindo `e2e/placement-result.spec.ts`).

---

## 6. Como Testar

1. Gere uma folha de nivelamento (por exemplo, **Soma**) em **Ponto de partida → No papel**.
2. Em **Corrigir folhas**, abra a folha, marque algumas questões certas, uma errada e clique em **"Parou aqui"**; confirme e salve.
3. Na tela de conclusão, clique em **"Ver detalhes"** para abrir **"Resultado do nivelamento — Soma"**.
4. Confira a tabela por etapa (`dominada`, `para treinar`, `parou aqui`), a lista **"Contas para rever"** separando erradas e não feitas, e clique em **"Imprimir resultado"** (1 página A4 retrato P&B).
5. Volte à **Home** e confira `"Ponto de partida em dd/mm · Ver nivelamento"` no cartão da trilha; abra também **Ver folhas → Ver resultado** e **Painel dos pais → Ver nivelamento**.

---

## 7. Pendências e Riscos

- Folhas de nivelamento corrigidas antes deste PR continuam exibindo apenas a etapa final e o aviso calmo `"Os detalhes deste nivelamento não foram guardados."`, sem link na Home (conforme especificado).
- Aguardando aprovação do Diretor para merge na `main` e posterior rebase do PR #21 (`release/0.15.0`) incluindo este recurso no relatório de release e no guia de uso.
