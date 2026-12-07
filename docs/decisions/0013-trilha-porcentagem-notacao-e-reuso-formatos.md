# ADR-0013: Trilha de Porcentagem — Notação Simbólica e Reuso dos Formatos

- **Status:** Aceito
- **Data:** 2026-12-07
- **Fase:** Fase 12 — Porcentagem (`0.13.0`)

## Contexto

Com as 7 trilhas já existentes (`addition`, `subtraction`, `multiplication`, `division`, `factors`, `fractions`, `decimals` — 70 etapas no total), o próximo degrau do currículo do 6º ano é **Porcentagem (`percent`, 15 etapas)**. A trilha envolve conversão entre porcentagem, decimal e fração irredutível, cálculo de porcentagem de um número, taxa percentual, acréscimo/desconto e cálculo inverso do total. É necessário integrar essa 8ª trilha mantendo aritmética 100% inteira (sem float), sem adicionar formatos de resposta novos, sem criar componentes novos de entrada, sem migrações SQLite e preservando bit-a-bit as 70 etapas existentes (goldens v1, v2, v3 e v4).

## Decisões

1. **Reuso integral dos formatos de resposta existentes (zero formato novo, zero componente novo):**
   - Todas as 15 etapas de `percent` reutilizam exclusivamente `Answer::Integer`, `Answer::Decimal` (ADR-0012) e `Answer::Fraction` (ADR-0011), com seus respectivos `AnswerKind` (`integer`, `decimal`, `fraction`) e `QuestionLayout` (`equation`, `blank`).
   - Os resultados são sempre positivos e em forma canônica (`canonical` para frações em `percent.03`; `canonical_decimal` para decimais em `percent.01`, `percent.10` e `percent.14`; inteiros exatos nas demais).
   - O `check_answer` / `check_answer_detailed` existente já cobre todos os casos: vírgula/ponto/sem zero inicial em `percent.01`, `percent.10` e `percent.14`; `NotSimplified` para fração não simplificada em `percent.03` (ex.: `25/100` → `NotSimplified`, `1/4` → `Correct`); inteiros em `percent.02`, `percent.04`, `percent.05..09`, `percent.11..13` e `percent.15`.

2. **Notação 100% simbólica nos prompts (sem palavras):**
   - Conversões: `"35%"`, `"0,35 = __%"`, `"1/4 = __%"`.
   - Porcentagem de um número: `"p% × n"` (ex.: `"25% × 80"`). A forma com palavras `"p% de n"` **não** é usada nos prompts; o cartão de exemplo (`StageIntroCard`) de `percent.05` explica explicitamente que `"10% × 80"` lê-se `"10% de 80"`.
   - Taxa percentual: `"a/b = __%"`.
   - Acréscimo e desconto: `"n + p%"` e `"n − p%"` (sinal menos tipográfico `U+2212`).
   - Inverso do total: `"p% × __ = r"`.
   - O parser visual `FractionText` (`src/lib/ui/fraction-parser.ts`) preserva `"%"`, `"+ p%"` e `"− p%"` sem alteração; frações `"a/b"` continuam empilhadas e `"__"` em `"__%"` continua renderizado como lacuna seguida de `"%"`.

3. **Incremento do motor (`ENGINE_VERSION = 5`) e catálogo unificado:**
   - `Track::Percent` (`"percent"`, 15 etapas, `track_bits = 8`) é adicionada ao catálogo unificado após `Track::Decimals` (total: **8 trilhas / 85 etapas**).
   - Pré-requisitos no catálogo: `decimals >= 03`, `fractions >= 03`, `multiplication >= 06` e `division >= 03` (mantendo a liberação manual pelos pais no Painel).
   - Metas iniciais de tempo (s/questão): `01=12`, `02=12`, `03=20`, `04=20`, `05=12`, `06=20`, `07=20`, `08=20`, `09..15=35`. Meta apertada (`-20%`), piso e Ritmo seguem as regras existentes sem alterações.
   - As 70 etapas anteriores (v1: 30, v2: 8, v3: 16, v4: 16) permanecem bit-a-bit idênticas, validadas pelos snapshots congelados `engine_v1_blocks.json` a `engine_v4_decimals.json`; `engine_v5_percent.json` congela as 15 etapas de `percent`.

4. **Etiquetas no Painel dos Pais e Impressão A4 P&B:**
   - Cinco etiquetas novas em `pt-BR.json`: `percent_convert`, `percent_of`, `percent_rate`, `percent_change` e `percent_inverse` (além da reutilização de `not_simplified` em `percent.03`).
   - Folhas A4 P&B mantêm 20 questões em 2 colunas × 10 linhas em 1 página exata; etapas com layout `blank` (`percent.02`, `percent.04`, `percent.11`, `percent.15`) não recebem `"= ____"` extra.

## Consequências

- **Zero migrações SQLite** (`CURRENT_MAX_MIGRATION` permanece em `4`).
- **Zero dependências novas** (Rust ou JS) e `capabilities/default.json` mantido em `["core:default"]`.
- **Zero componentes novos de entrada**: `NumericInput`, `NumericKeypad`, `FractionText` e `StageIntroCard` atendem integralmente a nova trilha.
