# Relatório da Fase 2 — Níveis e Progressão

**Branch:** `fase-2-progressao`
**Base:** `main` (`1246e41` / `v0.2.0-fase1`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Toda a camada pura de níveis, metas de tempo, avaliação de blocos e nivelamento da Fase 2 (`docs/05-roadmap.md`) foi implementada exclusivamente em `crates/core/src/levels` e `crates/core/src/progress`, sem IPC, sem UI, sem banco de dados, sem `float` e **sem nenhuma dependência nova**:

- **Documentação**: adicionada a seção `11. Especificação Numérica de Metas, Progressão e Nivelamento` ao final de `docs/03-regras-negocio.md`, sem alterar nenhum valor existente.
- **`crates/core/src/levels`**: catálogo puro das 30 etapas com `StageInfo`, `stage_info`, `first_stage`, `last_stage`, `next_stage`, `previous_stage` e `goal_seconds` (metas iniciais `12`/`20`/`35`, metas apertadas inteiras `10`/`16`/`28` e pisos `6`/`10`/`18`). Nomes legíveis permanecem fora do core (i18n `stage.<track>.<nn>` no frontend).
- **`crates/core/src/progress` — Avaliação de bloco**: `ProgressState`, `Outcome`, `BlockInput`, `BlockEvaluation` e `evaluate_block` com aritmética 100% inteira (sem `float` e sem overflow em `u64`), compartilhada entre Modo Tela e Modo Papel, aplicando a meta da etapa **antes** da transição e gerenciando `consecutive_approvals`, aperto de meta (`3` aprovações seguidas), reset em `Repeat`/`Regress`, proteção na etapa `01` e `track_completed` na última etapa.
- **`crates/core/src/progress` — Nivelamento**:
  - **Adaptativo (`AdaptivePlacement`)**: inicia na etapa `01`, 5 acertos seguidos dominam e sobem, 2 erros seguidos ou teto de 15 perguntas na mesma etapa encerram, dominar a última etapa encerra, posicionamento 1 etapa abaixo de `last_mastered` (ou `01`).
  - **Fixo (`evaluate_fixed_placement`)**: valida amostras contíguas `StageSample { stage, correct: 0..=4 }` a partir da etapa `01`, interrompe na primeira etapa com `correct ≤ 2`, posiciona 1 etapa abaixo de `last_mastered` (ou `01`).
  - **`ProgressState::from_placement`**: inicializa estado com `placed_by_placement = true`.

---

## 2. Decisões e ADRs

- **Nenhum ADR novo necessário**: nenhuma dependência externa foi adicionada.
- **Assinaturas defensivas em `levels/` e `AdaptivePlacement::record_answer`**:
  - `stage_info(&StageId) -> Result<StageInfo>` e `goal_seconds(&StageId, tightened: bool) -> Result<u32>` retornam `Result<_, CoreError>` para garantir que um `StageId` inválido (ex.: construído com `number: 99`) sempre produza `CoreError::Validation` sem `panic` nem retorno silencioso inválido.
  - `next_stage(&StageId) -> Option<StageId>` e `previous_stage(&StageId) -> Option<StageId>` retornam `None` nas bordas da trilha (e para etapas inválidas), sem `panic`.
  - `AdaptivePlacement::record_answer(&mut self, correct: bool) -> Result<()>` retorna `Err(CoreError::Validation)` caso chamado após `is_finished() == true`, evitando corrupção silenciosa de estado.
- **Uso de `u64` em `avg_millis_per_question`**: previne overflow mesmo para `total_seconds = u32::MAX`.

---

## 3. Alterações Principais

- `docs/03-regras-negocio.md` — adicionada seção `11. Especificação Numérica de Metas, Progressão e Nivelamento`.
- `crates/core/src/levels/mod.rs` — `StageInfo`, `first_stage`, `last_stage`, `next_stage`, `previous_stage`, `stage_info`, `goal_seconds`.
- `crates/core/src/progress/mod.rs` — re-exports do módulo `progress`.
- `crates/core/src/progress/evaluation.rs` — `ProgressState`, `Outcome`, `BlockInput`, `BlockEvaluation`, `evaluate_block`.
- `crates/core/src/progress/placement.rs` — `PlacementResult`, `StageSample`, `AdaptivePlacement`, `evaluate_fixed_placement`.
- `crates/core/src/lib.rs` — exposição pública dos módulos `levels` e `progress` e re-exports.
- `crates/core/tests/levels_and_progress_tests.rs` — suíte tabelada e exaustiva cobrindo todas as 30 etapas, limiares de acerto (`n = 20`, `10`, `15`), limiares de tempo (normal e apertado), transições de estado, varredura exaustiva contra função de referência independente, nivelamento adaptativo e fixo, e entradas inválidas.

---

## 4. Verificação

- `pnpm verify`: **10/10 passos verdes** (`svelte-check`, `prettier` + `eslint`, `check-no-hardcoded-colors`, `vitest`, `vite build`, `check-no-mocks-in-build`, `check-migrations`, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`).
- `cargo test -p degrau-core`: **19/19 testes verdes** (6 unitários + 5 do motor + **8 novos** de níveis/progressão/nivelamento):
  - `all_30_stages_match_official_levels_table_and_navigation`
  - `accuracy_thresholds_table_for_n_20_10_and_15`
  - `time_goal_exact_boundaries_normal_and_tightened`
  - `state_transitions_tightening_repeat_regress_first_and_last_stage`
  - `exhaustive_sweep_matches_independent_reference_implementation`
  - `adaptive_placement_scenarios_and_generate_block_integration`
  - `fixed_placement_scenarios_and_validation_errors`
  - `evaluate_block_rejects_invalid_inputs_without_panic`
- `pnpm test:e2e`: **1/1 smoke E2E verde**.

---

## 5. Como Testar

```bash
git checkout fase-2-progressao
cargo test -p degrau-core -- --nocapture
pnpm verify
```

---

## 6. Pendências e Riscos

- **Nenhuma pendência técnica** dentro do escopo da Fase 2.

---

## 7. Fechamento

- Tag criada: `v0.3.0-fase2`.
- DoD (4 níveis) conferido para o escopo da Fase 2:
  - Nível 1 (Banco): nenhuma migração alterada (`check-migrations` verde).
  - Nível 2 (Core): `crates/core` sem Tauri e sem `sqlx`; funções puras, aritmética 100% inteira, sem `unwrap()`/`expect()`/`panic!()` em produção; 30 etapas, progressão e nivelamento cobertos por testes tabelados e varredura exaustiva.
  - Nível 3 (IPC): contratos da Fase 0 preservados e verdes.
  - Nível 4 (Qualidade): `pnpm verify` 100% verde e CI remoto verde no PR.
