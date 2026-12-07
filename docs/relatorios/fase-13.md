# Relatório da Fase 13 — Trilha Potências e Raízes

**Branch:** `fase-13-potencias`  
**Base:** `main` (`facd96c` / `v0.13.0-fase12`)  
**Versão:** `0.14.0`  
**Status:** Concluída, verificada e pronta para revisão via Pull Request #16 (sem instaladores, sem tag e sem merge até aprovação do Diretor)

---

## 1. Resumo Executivo

A Fase 13 entregou a 9ª trilha completa do Degrau — **Potências e Raízes (`powers`)**, com **12 etapas progressivas** (`powers.01` a `powers.12`, elevando o catálogo unificado para **9 trilhas / 97 etapas**) e motor `ENGINE_VERSION = 6`, todas com resposta inteira positiva (`integer`), sem formato de resposta novo nem componente de entrada novo.

O componente visual `FractionText` foi generalizado para renderizar expoentes `n^k` como `<sup class="math-exp">k</sup>` (com `line-height: 0`, sem aumentar a altura de linha nas folhas A4) e preservar `√` com leitura acessível (`aria-label`) natural em todas as 8 superfícies (tela de bloco, nivelamento, revisão, folha A4, gabarito, caixa `Exemplo`, relatório imprimível e Painel dos Pais). Para garantir que o glifo `√` (`U+221A`) renderize de forma determinística e sem fallback para fonte do sistema em qualquer SO, foi embutido o arquivo local `static/fonts/degrau-math.ttf` (`@font-face` `"DegrauMath"`, `unicode-range: U+221A`, 844 bytes), sem novas dependências nem acesso à rede.

A entrega mantém **zero novas migrações SQLite** (esquema permanece na versão `4`), **zero novas dependências** (Rust e JS), `capabilities/default.json` em `["core:default"]`, e preservação **bit-a-bit** das **85 etapas anteriores** (`v1` a `v5`). Os instaladores oficiais `0.12.0` e a pasta real `%APPDATA%\com.degrau.desktop` não foram tocados.

### Matriz de Cobertura (Item → Teste)

| Item da Especificação (Fase 13) | Status | Evidência / Teste que Cobre |
| :--- | :--- | :--- |
| ADR-0014 (`0014-trilha-potencias-raizes-notacao-expoente-e-glifo-raiz.md`), `docs/03` (§25), `docs/05-roadmap.md` (Fase 13 em andamento e próximos tópicos) | Entregue | `docs/decisions/0014-trilha-potencias-raizes-notacao-expoente-e-glifo-raiz.md`, `docs/03-regras-negocio.md`, `docs/05-roadmap.md` |
| Notação simbólica (`n^k`, `√n`, `√(expressão)`, `+`, `−`, `×`) exibida como `<sup>` e `√` sem decidir acerto nem layout; `aria-label` natural (`"6 ao quadrado"`, `"4 ao cubo"`, `"2 elevado a 5"`, `"raiz quadrada de 49"`, `"raiz quadrada de 3 ao quadrado mais 4 ao quadrado"`) | Entregue | `src/routes/phase13.spec.ts` (28 prompts reais), `e2e/smoke.spec.ts` (Fase 13) |
| Glifo `√` (`U+221A`) embutido localmente (`static/fonts/degrau-math.ttf`, `@font-face` `"DegrauMath"`), validado via `document.fonts.check` e renderização em canvas sem fallback para fonte do sistema, sem dependência nova e sem rede | Entregue | `e2e/smoke.spec.ts` (Fase 13 — `fontAudit`), `scripts/check-offline.js` |
| Impressão A4: expoente `<sup>` com `line-height: 0` sem inflar altura de linha; 1 página A4 exata para 20 questões (2 colunas × 10 linhas) + caixa `Exemplo` | Entregue | `src/routes/phase13.spec.ts`, `e2e/smoke.spec.ts` (Fase 13 — `page.pdf` 1 página) |
| Geradores `powers.01..12` (12 etapas × 1.000 seeds × 20 questões = 240.000 questões), parser/avaliador independente com precedência de operadores e raiz inteira exata, faixas, quadrados perfeitos, resultado `<= 10000` na etapa 06, bases/radicandos sem 0 e 1, resultado positivo, 9 triplas pitagóricas, unicidade (rodadas completas e sem consecutivas quando espaço `< 20`), determinismo, variação por seed, `layout` e `error_tags` | Entregue | `crates/core/tests/phase13_powers_engine_tests.rs::all_12_powers_stages_independently_validated_across_1000_seeds`, `crates/core/tests/engine_tests.rs::all_97_stages_satisfy_constraints_across_1000_seeds` |
| `check_answer` / `check_answer_detailed`: inteiros (incluindo `10^6 = 1000000` de 7 dígitos), espaços e entradas inválidas (`""`, letras, `"7^2"`, `"√49"`, `"7,0"`, negativos) sem `panic` | Entregue | `crates/core/tests/phase13_powers_engine_tests.rs::check_answer_handles_powers_integers_and_invalid_inputs_without_panic` |
| `ENGINE_VERSION = 6`; goldens `v1` (30), `v2` (8), `v3` (16), `v4` (16) e `v5` (15) bit-a-bit intactos; novo golden `v6` congelado (`engine_v6_powers.json`) | Entregue | `engine_tests::golden_snapshot_matches_frozen_engine_v1_output`, `phase9_factors_engine_tests::...v2...`, `phase10_fractions_engine_tests::...v3...`, `phase11_decimals_engine_tests::...v4...`, `phase12_percent_engine_tests::...v5...`, `phase13_powers_engine_tests::golden_snapshot_matches_engine_v6_powers_output` |
| Metas iniciais (`01..05=12`, `06=20`, `07=12`, `08=12`, `09=20`, `10..12=35`), apertada, piso e Ritmo (`97` etapas × `2` × `4` = `776` combinações) | Entregue | `phase13_powers_engine_tests::powers_catalog_prerequisites_and_time_goals_match_spec`, `levels_and_progress_tests::all_30_stages_match_official_levels_table_and_navigation`, `phase8_real_use_tests::scaled_goal_seconds_exhaustive_table_matches_independent_reference` |
| Pré-requisitos (`multiplication >= 06`, `division >= 03`), `track_locked` nos 4 pontos de entrada e liberação manual pelos pais | Entregue | `crates/store-sqlite/tests/phase13_powers_persistence_tests.rs::powers_prerequisites_all_four_guards_and_manual_unlock`, `src/lib/data/contracts.spec.ts`, `src/routes/phase13.spec.ts` |
| Persistência: snapshot de folha `powers` reimprime e corrige idêntico (`answers` e `marks`), Painel dos Pais agrega as 4 etiquetas (`power`, `root`, `order_ops`, `pythagoras`) e backup/restauração roundtrip | Entregue | `crates/store-sqlite/tests/phase13_powers_persistence_tests.rs::powers_worksheets_answers_and_marks_panel_tags_and_backup_roundtrip` |
| Frontend sem componente de entrada novo: catálogo dinâmico (9 trilhas), 12 etapas, 12 exemplos exatos e 4 etiquetas em `pt-BR.json`, exibição nas 8 superfícies via `FractionText`, mocks DEV e sem regressão em frações, decimais e porcentagem | Entregue | `src/routes/phase13.spec.ts`, `src/routes/phase10.spec.ts`, `src/routes/phase11.spec.ts`, `src/routes/phase12.spec.ts` |
| E2E Playwright: `powers.01` com `<sup>` visível, `powers.12` com raiz e expoentes, fonte embutida para `√`, `StageIntroCard` uma vez, folha A4 em 1 página exata, 9 E2E anteriores verdes, zero requisições externas e zero `pageerror` | Entregue | `e2e/smoke.spec.ts` (10/10 fluxos verdes) |
| Versão `0.14.0` alinhada, 51 contratos IPC, `check-channel`, 0 cores hardcoded, 0 mocks no build, 0 migrações novas, 0 dependências novas | Entregue | `pnpm verify` (14/14 passos), `src-tauri/src/contracts.rs`, `src/lib/data/contracts.spec.ts` |

---

## 2. Decisões e ADRs

- **ADR-0014 (`docs/decisions/0014-trilha-potencias-raizes-notacao-expoente-e-glifo-raiz.md`):** formaliza a notação simbólica (`n^k`, `√n`, `√(expressão)`), a generalização do parser visual `FractionText` para renderizar `<sup>` sem alterar a altura de linha e gerar `aria-label` natural em pt-BR, a inclusão da fonte TrueType local mínima `static/fonts/degrau-math.ttf` (`@font-face` `"DegrauMath"`, `unicode-range: U+221A`) para garantir o glifo `√` sem fallback em qualquer SO, e `ENGINE_VERSION = 6` preservando as 85 etapas `v1`–`v5`.
- **Ajuste em `crates/core/src/engine/question.rs`:** inteiros puros (sem `"/"`) passaram a usar `parse_unsigned_integer` em vez do limite de 6 dígitos de componentes fracionários, permitindo validar `10^6 = 1000000` (7 dígitos) em `powers.05` enquanto mantém a rejeição de numeradores/denominadores de fração com mais de 6 dígitos (ADR-0011).
- **Sem migração SQLite** (`CURRENT_MAX_MIGRATION = 4`) e **sem dependências novas** (Rust ou JS). `capabilities/default.json` mantido em `["core:default"]`.

---

## 3. Alterações Principais

- **Core Rust (`crates/core`):**
  - `engine/generators/powers.rs`: geradores puros determinísticos em aritmética inteira para `powers.01` a `powers.12`.
  - `engine/stage.rs`, `engine/mod.rs`, `engine/generators/mod.rs`, `engine/question.rs`: `Track::Powers` (`12` etapas, catálogo total `9` trilhas / `97` etapas), `ENGINE_VERSION = 6`, `track_bits = 9`, suporte a inteiros de 7 dígitos (`10^6 = 1000000`).
  - `levels/mod.rs`: `Track::Powers` no catálogo com pré-requisitos `[multiplication >= 6, division >= 3]` e metas oficiais.
  - `tests/phase13_powers_engine_tests.rs` e `tests/golden/engine_v6_powers.json`: 240.000 questões validadas por parser independente com precedência, `check_answer` completo e snapshot `v6` congelado.
- **Persistência SQLite (`crates/store-sqlite`):**
  - `tests/phase13_powers_persistence_tests.rs`: pré-requisitos, 4 guardas `track_locked`, liberação manual, folhas reimpressas/corrigidas em `answers` e `marks`, 4 etiquetas no Painel dos Pais e roundtrip de backup/restauração.
- **Contratos & Versão (`0.14.0`):**
  - `package.json`, `crates/{core,store-sqlite}/Cargo.toml`, `src-tauri/{Cargo.toml,tauri.conf.json}`, `src-tauri/src/contracts.rs`, fixtures JSON de contrato (51 comandos, 9 trilhas), `src/lib/data/types.ts` e mocks DEV.
- **Frontend & Tipografia (`src`, `static`):**
  - `static/fonts/degrau-math.ttf` e `src/app.css`: fonte embutida `"DegrauMath"` (`U+221A`, `font-src 'self'`) e classe `.math-exp` (`line-height: 0`).
  - `src/lib/ui/fraction-parser.ts` e `src/lib/ui/FractionText.svelte`: suporte a `power` (`<sup>`) e leitura natural de expoentes e `√` em `aria-label`, aplicado automaticamente nas 8 superfícies de exibição.
  - `src/lib/i18n/locales/pt-BR.json`, `src/lib/panel/format.ts`, `src/routes/+page.svelte`: `track.powers`, 12 nomes, 12 exemplos exatos e 4 etiquetas (`power`, `root`, `order_ops`, `pythagoras`).
  - `src/routes/phase13.spec.ts` e `e2e/smoke.spec.ts`: cobertura Vitest e Playwright E2E da Fase 13.

---

## 4. Verificação

- **`pnpm verify`**: **14/14 PASSOU** (`check-versions` em `0.14.0`, `check-channel`, `svelte-check` 0 erros / 0 avisos, `prettier --check` + `eslint`, 0 cores hardcoded em 27 `.svelte`, Vitest 11/11 arquivos / 67/67 testes, `vite build`, 0 mocks no build, `check-offline`, `test-check-offline`, `check-migrations`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` 100% verde incluindo 240.000 questões de potências/raízes + goldens `v1` a `v6`).
- **`pnpm test:e2e`**: **10/10 PASSOU** (9 fluxos anteriores + novo fluxo E2E da Fase 13 validando fonte embutida `"DegrauMath"` para `√`, `powers.01` com `<sup>2</sup>`, `powers.12` com `√(3² + 4²)`, `StageIntroCard` uma vez, folha A4 em **1 página exata**, zero requisições externas e zero `pageerror`).

---

## 5. Como Testar

1. Revisar o PR #16 e os checks de CI (3/3 verdes).
2. Localmente na branch `fase-13-potencias` (`pnpm dev`, ou binário de teste sempre com `DEGRAU_DATA_DIR` isolado — nunca `%APPDATA%\com.degrau.desktop`):
   - Criar aluno, conferir a 9ª trilha **Potências e raízes** bloqueada na Home e liberar no **Painel dos pais** com PIN.
   - Em `powers.01`, confirmar `StageIntroCard` na 1ª vez, expoente sobrescrito `6²` sem `^` e resposta `36`.
   - Em `powers.12`, confirmar `√(3² + 4²)` com glifo `√` e dois expoentes sobrescritos e resposta `5`.
   - Gerar 1 folha A4 de `powers.12` e conferir caixa `Exemplo`, 20 questões em 1 página A4 sem aumento de altura de linha e gabarito separado.

---

## 6. Pendências e Riscos

- **Nenhum instalador `.exe`/`.msi` foi gerado** e a tag `v0.14.0-fase13` ainda **não** foi criada; ambos aguardam aprovação explícita do Diretor no PR #16.
- A pasta real `%APPDATA%\com.degrau.desktop` e os instaladores `0.12.0` em `D:\degrau-instaladores\0.12.0\` permanecem intactos.
- Nenhuma fase nova foi iniciada.

---

## 7. Fechamento

- **Tag:** pendente de aprovação do Diretor (`v0.14.0-fase13` será criada somente após aprovação e merge do PR #16).
- **DoD:** código, documentação, ADR-0014, fonte embutida `DegrauMath`, `pnpm verify` (14/14) e `pnpm test:e2e` (10/10) verificados.
