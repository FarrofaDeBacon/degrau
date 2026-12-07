# Relatório da Fase 12 — Trilha Porcentagem

**Branch:** `fase-12-porcentagem`  
**Base:** `main` (`6d9e1a5`)  
**Versão:** `0.13.0`  
**Status:** Concluída, verificada e pronta para revisão via Pull Request #15 (sem instaladores, sem tag e sem merge até aprovação do Diretor)

---

## 1. Resumo Executivo

A Fase 12 entregou a 8ª trilha completa do Degrau — **Porcentagem (`percent`)**, com **15 etapas progressivas** (`percent.01` a `percent.15`, elevando o catálogo unificado para **8 trilhas / 85 etapas**) e motor `ENGINE_VERSION = 5`, reutilizando integralmente os formatos de resposta existentes (`integer`, `decimal`, `fraction`) sem criar formato novo nem componente de entrada novo.

A entrega mantém **zero novas migrações SQLite** (esquema permanece na versão `4`), **zero novas dependências** (Rust e JS), `capabilities/default.json` em `["core:default"]`, e preservação **bit-a-bit** das **70 etapas anteriores** (`v1`: 30, `v2`: 8, `v3`: 16, `v4`: 16). Os instaladores oficiais `0.12.0` e a pasta real `%APPDATA%\com.degrau.desktop` não foram tocados.

### Matriz de Cobertura (Item → Teste)

| Item da Especificação (Fase 12) | Status | Evidência / Teste que Cobre |
| :--- | :--- | :--- |
| ADR-0013 (`0013-trilha-porcentagem-notacao-e-reuso-formatos.md`), `docs/03` (§24), `docs/05-roadmap.md` (Fase 12 em andamento, Fase 13 potências e raízes, próximos tópicos) | Entregue | `docs/decisions/0013-trilha-porcentagem-notacao-e-reuso-formatos.md`, `docs/03-regras-negocio.md`, `docs/05-roadmap.md` |
| Notação 100% simbólica nos prompts (`"35%"`, `"p% × n"`, `"n + p%"`, `"n − p%"`, `"a/b = __%"`, `"p% × __ = r"`; sem `"p% de n"`) | Entregue | `crates/core/tests/phase12_percent_engine_tests.rs::all_15_percent_stages_independently_validated_across_1000_seeds` |
| `FractionText` não altera `"%"` nem `"+ p%"` / `"− p%"`; empilha `"a/b"` em `"a/b = __%"`; mantém `"__%"` e `"p% × __ = r"` como lacuna (`>= 25` prompts); sem regressão em frações e decimais | Entregue | `src/routes/phase12.spec.ts`, `src/routes/phase10.spec.ts`, `src/routes/phase11.spec.ts` |
| Geradores `percent.01..15` (15 etapas × 1.000 seeds × 20 questões = 300.000 questões), parse e aritmética inteira independentes, conjuntos de `p`, divisibilidade (`100 ∣ n·p` em `09`/`12`/`13`/`15`, `100 ∤ n·p` em `10`), faixas, resultados positivos e canônicos, unicidade (e rodada 1 + sem consecutivas em `03`), determinismo, variação por seed, `layout` e `error_tags` | Entregue | `crates/core/tests/phase12_percent_engine_tests.rs::all_15_percent_stages_independently_validated_across_1000_seeds`, `crates/core/tests/engine_tests.rs::all_85_stages_satisfy_constraints_across_1000_seeds` |
| `check_answer` / `check_answer_detailed`: `01` (`"0,35"`, `"0.35"`, `",35"`), `03` (`"25/100"` ⇒ `NotSimplified`, `"1/4"` ⇒ `Correct`), `02`/`04`/`11`/`15` (inteiro), `10` (decimal 1 casa), `14` (inteiro ou decimal canônico) e entradas inválidas sem `panic` | Entregue | `crates/core/tests/phase12_percent_engine_tests.rs::check_answer_covers_all_percent_formats_and_invalid_inputs_without_panic` |
| `ENGINE_VERSION = 5`; goldens `v1` (30), `v2` (8), `v3` (16) e `v4` (16) bit-a-bit intactos; novo golden `v5` congelado (`engine_v5_percent.json`) | Entregue | `engine_tests::golden_snapshot_matches_frozen_engine_v1_output`, `phase9_factors_engine_tests::golden_snapshot_matches_engine_v2_factors_output`, `phase10_fractions_engine_tests::golden_snapshot_matches_engine_v3_fractions_output`, `phase11_decimals_engine_tests::golden_snapshot_matches_engine_v4_decimals_output`, `phase12_percent_engine_tests::golden_snapshot_matches_engine_v5_percent_output` |
| Metas iniciais (`01=12`, `02=12`, `03=20`, `04=20`, `05=12`, `06=20`, `07=20`, `08=20`, `09..15=35`), apertada, piso e Ritmo (`85` etapas × `2` × `4` = `680` combinações) | Entregue | `phase12_percent_engine_tests::percent_catalog_prerequisites_and_time_goals_match_spec`, `levels_and_progress_tests::all_30_stages_match_official_levels_table_and_navigation`, `phase8_real_use_tests::scaled_goal_seconds_exhaustive_table_matches_independent_reference` |
| Pré-requisitos (`decimals >= 03`, `fractions >= 03`, `multiplication >= 06`, `division >= 03`), `track_locked` nos 4 pontos de entrada e liberação manual pelos pais | Entregue | `crates/store-sqlite/tests/phase12_percent_persistence_tests.rs::percent_prerequisites_all_four_guards_and_manual_unlock`, `src/lib/data/contracts.spec.ts`, `src/routes/phase12.spec.ts` |
| Persistência: snapshot de folha `percent` reimprime e corrige idêntico nos modos `answers` e `marks`; Painel dos Pais agrega as 5 etiquetas (`percent_convert`, `percent_of`, `percent_rate`, `percent_change`, `percent_inverse`) e `not_simplified`; backup/restauração roundtrip | Entregue | `crates/store-sqlite/tests/phase12_percent_persistence_tests.rs::percent_screen_paper_answers_and_marks_panel_tags_and_backup_roundtrip` |
| Frontend sem componente novo: catálogo dinâmico (8 trilhas), 15 nomes de etapas e 15 exemplos exatos em `pt-BR.json`, 5 etiquetas humanas + explicação, mocks DEV, folha A4 P&B (`blank` em `02`, `04`, `11`, `15` sem `"= ____"` extra) | Entregue | `src/routes/phase12.spec.ts`, `src/lib/data/contracts.spec.ts` |
| E2E Playwright: `percent.01` digitando `"0,35"`, `percent.04` com fração empilhada e lacuna `"__%"`, `StageIntroCard` uma vez, folha A4 em 1 página exata (`emulateMedia print` + `page.pdf`), 8 E2E existentes verdes, zero requisições externas e zero `pageerror` | Entregue | `e2e/smoke.spec.ts` (9/9 fluxos verdes) |
| Versão `0.13.0` alinhada, 51 contratos IPC, `check-channel`, 0 cores hardcoded, 0 mocks no build, 0 migrações novas, 0 dependências novas | Entregue | `pnpm verify` (14/14 passos), `src-tauri/src/contracts.rs`, `src/lib/data/contracts.spec.ts` |

---

## 2. Decisões e ADRs

- **ADR-0013 (`docs/decisions/0013-trilha-porcentagem-notacao-e-reuso-formatos.md`):** formaliza a notação 100% simbólica nos prompts, o reuso integral de `Answer::Integer`, `Answer::Decimal` e `Answer::Fraction` sem criar formato nem componente novo, `ENGINE_VERSION = 5` preservando as 70 etapas v1–v4, os pré-requisitos de `percent`, as metas iniciais de tempo e as 5 etiquetas novas no Painel dos Pais.
- **Coerência em `percent.14` (`crates/core/src/engine/question.rs`):** como `percent.14` produz resultados canônicos inteiros ou decimais exatos, a aceitação tolerante de `"115,0"` / `"115.0"` quando o resultado canônico é inteiro segue a mesma regra já aplicada em `decimals` (ADR-0012).
- **Sem migração SQLite** (`CURRENT_MAX_MIGRATION = 4`) e **sem dependências novas** (Rust ou JS). `capabilities/default.json` mantido em `["core:default"]`.

---

## 3. Alterações Principais

- **Core Rust (`crates/core`):**
  - `engine/generators/percent.rs`: geradores puros determinísticos em aritmética inteira para `percent.01` a `percent.15`.
  - `engine/stage.rs`, `engine/mod.rs`, `engine/generators/mod.rs`: `Track::Percent` (`15` etapas, catálogo total `8` trilhas / `85` etapas), `ENGINE_VERSION = 5`, `track_bits = 8`.
  - `engine/question.rs`: aceitação de decimal equivalente a inteiro em `percent.14`.
  - `levels/mod.rs`: entrada de `Track::Percent` no catálogo com pré-requisitos `[decimals >= 3, fractions >= 3, multiplication >= 6, division >= 3]` e metas iniciais oficiais.
  - `tests/phase12_percent_engine_tests.rs` e `tests/golden/engine_v5_percent.json`: 300.000 questões validadas independentemente, `check_answer` completo e snapshot `v5` congelado.
- **Persistência SQLite (`crates/store-sqlite`):**
  - `tests/phase12_percent_persistence_tests.rs`: pré-requisitos, 4 guardas `track_locked`, liberação manual, Modo Tela com `NotSimplified` em `percent.03`, folhas em `answers` e `marks`, 5 etiquetas + `not_simplified` no Painel dos Pais e roundtrip completo de backup/restauração.
- **Contratos & Versão (`0.13.0`):**
  - `package.json`, `crates/{core,store-sqlite}/Cargo.toml`, `src-tauri/{Cargo.toml,tauri.conf.json}`, `src-tauri/src/contracts.rs`, fixtures JSON de contrato (51 comandos, 8 trilhas), `src/lib/data/types.ts` e mocks DEV (`mock-backend.ts`, `mock-system-repository.ts`, `mock-backup-repository.ts`, `mock-report-repository.ts`).
- **Frontend (`src`):**
  - `src/lib/i18n/locales/pt-BR.json` e `src/lib/panel/format.ts`: `track.percent`, 15 nomes de etapa, os 15 exemplos exatos especificados e 5 etiquetas (`percent_convert`, `percent_of`, `percent_rate`, `percent_change`, `percent_inverse`).
  - `src/routes/+page.svelte`: ícone `Percent` de `lucide-svelte` para a trilha `percent` (nenhum componente novo criado).
  - `src/routes/phase12.spec.ts` e `e2e/smoke.spec.ts`: cobertura Vitest e Playwright E2E da Fase 12.

---

## 4. Verificação

- **`pnpm verify`**: **14/14 PASSOU** (`check-versions` em `0.13.0`, `check-channel`, `svelte-check` 0 erros / 0 avisos, `prettier --check` + `eslint`, 0 cores hardcoded em 27 `.svelte`, Vitest 10/10 arquivos / 63/63 testes, `vite build`, 0 mocks no build, `check-offline`, `test-check-offline`, `check-migrations`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` 100% verde incluindo 300.000 questões de porcentagem + goldens v1/v2/v3/v4/v5).
- **`pnpm test:e2e`**: **9/9 PASSOU** (8 fluxos anteriores + novo fluxo E2E da Fase 12 cobrindo `percent.01` com `"0,35"`, `percent.04` com fração empilhada + `"__%"`, `StageIntroCard` uma vez, folha A4 em **1 página exata**, zero requisições externas e zero `pageerror`).

---

## 5. Como Testar

1. Revisar o PR #15 e os checks de CI (3/3 verdes).
2. Localmente na branch `fase-12-porcentagem` (`pnpm dev`, ou binário de teste sempre com `DEGRAU_DATA_DIR` isolado — nunca `%APPDATA%\com.degrau.desktop`):
   - Criar aluno, conferir a 8ª trilha **Porcentagem** bloqueada na Home e liberar no **Painel dos pais** com PIN.
   - Em `percent.01`, confirmar `StageIntroCard` na 1ª vez, prompt simbólico `"35%"` e aceitação de `"0,35"`.
   - Em `percent.03`, testar `"25/100"` (feedback calmo de simplificação) e `"1/4"`.
   - Em `percent.04`, confirmar fração empilhada + lacuna `"__%"` sem `"= ____"` extra na folha A4.
   - Gerar 1 folha A4 de `percent.04` e conferir caixa `Exemplo`, 20 questões em 1 página A4 e gabarito separado.

---

## 6. Pendências e Riscos

- **Nenhum instalador `.exe`/`.msi` foi gerado** e a tag `v0.13.0-fase12` ainda **não** foi criada; ambos aguardam aprovação explícita do Diretor no PR #15.
- A pasta real `%APPDATA%\com.degrau.desktop` e os instaladores `0.12.0` em `D:\degrau-instaladores\0.12.0\` permanecem intactos.
- Fase 13 (potências e raízes) não foi iniciada.

---

## 7. Fechamento

- **Tag:** pendente de aprovação do Diretor (`v0.13.0-fase12` será criada somente após aprovação e merge do PR #15).
- **DoD:** código, documentação, ADR-0013, `pnpm verify` (14/14) e `pnpm test:e2e` (9/9) verificados.
