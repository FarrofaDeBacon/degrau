# Relatório da Fase 1 — Motor de Exercícios

**Branch:** `fase-1-motor`
**Base:** `main` (`4cd35a9` / `v0.1.0-fase0`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Todo o motor determinístico de geração e correção de exercícios da Fase 1 (`docs/05-roadmap.md`) foi implementado exclusivamente em `crates/core/src/engine`, sem IPC, sem UI, sem banco de dados e **sem nenhuma dependência nova**:

- **Documentação**: adicionada a seção `10. Especificação dos Geradores` ao final de `docs/03-regras-negocio.md`, detalhando as 30 etapas sem alterar nenhum valor existente.
- **PRNG determinístico próprio**: `SplitMix64` (Steele, Lea, Flood 2014) em `crates/core/src/engine/prng.rs`, sem crate `rand`, com rejection sampling sem viés, Fisher-Yates e testes contra vetores de referência independentes (`seed = 0`, `1`, `42`).
- **Modelo e API pública**: `ENGINE_VERSION = 1`, `Track`, `StageId` (`<track>.<nn>` para as 30 etapas oficiais), `Answer` (`Integer(i64)` e `QuotientRemainder { quotient, remainder }`), `Question`, `generate_block(&StageId, u64, usize) -> Result<Vec<Question>, CoreError>` e `check_answer(&Question, &str) -> bool`.
- **30 geradores completos across 4 trilhas**:
  - Soma (`addition.01` a `addition.09`)
  - Subtração (`subtraction.01` a `subtraction.09`, sempre `a > b`, operador U+2212 `−`)
  - Multiplicação (`multiplication.01` a `multiplication.07`, ordem dos fatores variando por seed, operador U+00D7 `×`, tags `times_table_<n>` e `place_value`)
  - Divisão (`division.01` a `division.05`, dividendo primeiro, operador U+00F7 `÷`, exatas e com resto `q r resto`, tags `times_table_<a>` e `remainder`)
- **Regras de bloco**: sem repetição quando o espaço único permite; quando o espaço único é menor que `n` (`addition.01` e `subtraction.01`, com 10 pares cada), enumera todas as questões, embaralha por seed e completa em rodadas sem nunca repetir questões em posições consecutivas; `n = 0` retorna vetor vazio; etapa inexistente retorna `CoreError::Validation`; zero `unwrap()`/`expect()`/`panic!()` em produção.
- **Snapshot Golden versionado**: `crates/core/tests/golden/engine_v1_blocks.json` congelando a saída das 30 etapas para a seed fixa `20261202` (`n = 20`).

---

## 2. Decisões e ADRs

- **Nenhum ADR novo necessário**: nenhuma dependência foi adicionada (zero crates novas em `Cargo.toml` e zero pacotes novos em `package.json`).
- **Unicidade de pares ordenados em multiplicação (`multiplication.01`..`04`)**: em etapas de 2 tabuadas como `{3, 4} × 1..10`, existem apenas 19 fatos não ordenados (pois `{3, 4}` se repete), mas 36 pares ordenados distintos (`a × b` vs `b × a`). O pool utiliza pares ordenados distintos (mesmo critério de `addition.01`), permitindo blocos de 20 questões 100% únicas sem repetição de prompt e com variação natural da ordem dos fatores pela seed; quando ambos os fatores pertencem à tabuada da etapa (ex.: `3 × 4` em `multiplication.02`), ambas as etiquetas (`times_table_3`, `times_table_4`) são emitidas em ordem determinística.
- **Serialização JSON de `Answer`**: adotada marcação adjacente `#[serde(tag = "kind", content = "value", rename_all = "snake_case")]`, garantindo compatibilidade direta com `serde_json` para variantes tupla (`Integer(i64)`) e struct (`QuotientRemainder { quotient, remainder }`) nos futuros snapshots `worksheet.items_json`.

---

## 3. Alterações Principais

- `docs/03-regras-negocio.md` — adicionada seção `10. Especificação dos Geradores`.
- `crates/core/src/lib.rs` — exposição pública de `engine` e re-exports (`ENGINE_VERSION`, `Track`, `StageId`, `Answer`, `Question`, `generate_block`, `check_answer`).
- `crates/core/src/engine/mod.rs` — constante `ENGINE_VERSION`, derivação determinística de seed por etapa e função `generate_block`.
- `crates/core/src/engine/prng.rs` — `SplitMix64`, `next_bounded`, `next_range_i64`, `next_bool`, `shuffle` e testes de vetores conhecidos.
- `crates/core/src/engine/stage.rs` — `Track` e `StageId` (parse, `Display`, `Serialize`/`Deserialize`, validação e catálogo de 30 etapas).
- `crates/core/src/engine/question.rs` — `Answer`, `Question`, `check_answer` (normalização de espaços e formatos `"5 r 2"`, `"5r2"`, `"5 R 2"`, rejeição segura de inválidos) e testes unitários.
- `crates/core/src/engine/generators/{mod,addition,subtraction,multiplication,division}.rs` — `select_from_pool`, `sample_unique` e os 30 geradores das 4 trilhas.
- `crates/core/tests/engine_tests.rs` — testes de propriedades para todas as 30 etapas × 1000 seeds (600.000 questões), unicidade/não-consecutividade, determinismo, variação de seeds e ordem de fatores, casos de borda e validação golden.
- `crates/core/tests/golden/engine_v1_blocks.json` — snapshot golden versionado da `ENGINE_VERSION = 1`.
- `.prettierignore` — adicionado `crates/core/tests/golden/` para preservar snapshots golden congelados.

---

## 4. Verificação

- `pnpm verify`: **10/10 passos verdes** (`svelte-check`, `prettier` + `eslint`, `check-no-hardcoded-colors`, `vitest`, `vite build`, `check-no-mocks-in-build`, `check-migrations`, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`).
- Testes novos em `degrau-core` (`cargo test -p degrau-core`): **11/11 testes verdes** (6 unitários + 5 de integração):
  - `splitmix64_matches_known_reference_vectors` (vetores oficiais para seeds `0`, `1` e `42`)
  - `bounded_and_range_never_panic_and_respect_bounds`
  - `stage_id_catalog_has_exact_30_stages_and_roundtrips` e `stage_id_rejects_invalid_inputs`
  - `check_answer_handles_integer_valid_and_invalid_inputs` e `check_answer_handles_quotient_remainder_formats_and_invalid_inputs`
  - `all_30_stages_satisfy_constraints_across_1000_seeds` (30 etapas × 1000 seeds × 20 questões = 600.000 questões validadas com cálculo independente a partir do `prompt`)
  - `determinism_and_variation_across_seeds`
  - `multiplication_factor_order_varies_by_seed`
  - `edge_cases_zero_count_and_invalid_stage`
  - `golden_snapshot_matches_frozen_engine_v1_output`
- `pnpm test:e2e`: **1/1 smoke E2E verde** (sem regressão na Fase 0).

---

## 5. Como Testar

```bash
git checkout fase-1-motor
cargo test -p degrau-core -- --nocapture
pnpm verify
```

Para conferir a integridade do snapshot golden, qualquer alteração em um gerador fará o teste `golden_snapshot_matches_frozen_engine_v1_output` falhar imediatamente, exigindo incremento de `ENGINE_VERSION` e registro de ADR.

---

## 6. Pendências e Riscos

- **Nenhuma pendência técnica** dentro do escopo da Fase 1.
- **Observação de infraestrutura externa (CI)**: durante o fechamento da Fase 0, o GitHub Actions estava em `major_outage` global (`githubstatus.com`). O status do CI no PR desta Fase 1 será informado diretamente na entrega.

---

## 7. Fechamento

- Tag criada: `v0.2.0-fase1`.
- DoD (4 níveis) conferido para o escopo da Fase 1:
  - Nível 1 (Banco): nenhuma migração alterada (`check-migrations` verde).
  - Nível 2 (Core): `crates/core` sem Tauri, sem `sqlx`, sem `rand`; todos os 30 geradores cobertos por 1000 seeds (resposta independente, faixas, restrições de vai-um/empresta/resto, sem repetição, determinismo e golden); `run_store_contract_suite` verde.
  - Nível 3 (IPC): contratos da Fase 0 intactos e validados em Rust e Vitest.
  - Nível 4 (Qualidade): `pnpm verify` 100% verde antes de cada commit.
