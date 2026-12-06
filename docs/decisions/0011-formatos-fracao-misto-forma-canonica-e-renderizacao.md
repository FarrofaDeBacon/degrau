# ADR-0011: Formatos de Resposta Fração e Número Misto, Forma Canônica e Renderização

- **Status:** Aceito
- **Data:** 2026-12-06
- **Fase:** Fase 10 — Frações (`0.11.0`)

## Contexto

Com a introdução da trilha **Frações (`fractions`, 16 etapas)**, o Degrau passa a exigir respostas em formato de fração irredutível (`3/4`) e de número misto (`1 3/4`), além de inteiros (`2`) e quociente/resto (`5 r 2`). Também é necessário diferenciar pedagogicamente um erro de cálculo (`wrong`), uma resposta numericamente correta porém não simplificada (`not_simplified`) e uma resposta numericamente correta escrita em formato impróprio/misto diferente do esperado (`wrong_format`), mantendo 100% de compatibilidade com as 38 etapas existentes (v1 e v2), com snapshots antigos de folhas e com o esquema de banco v4 (sem nova migração).

## Decisões

1. **Novos formatos de `Answer`, `AnswerKind` e `SnapshotAnswer` (aditivos, sem migração de banco):**
   - `Answer` ganha `Fraction { numerator: i64, denominator: i64 }` e `Mixed { whole: i64, numerator: i64, denominator: i64 }`, sempre com `denominator >= 2`, `numerator >= 1`, `numerator < denominator`, `gcd(numerator, denominator) == 1` e `whole >= 1` (em `Mixed`).
   - `AnswerKind` no DTO ganha `"fraction"` e `"mixed"` (junto de `"integer"` e `"quotient_remainder"`).
   - `SnapshotAnswer` em `worksheet.items_json` ganha `{ "kind": "fraction", "numerator": n, "denominator": d }` e `{ "kind": "mixed", "whole": w, "numerator": n, "denominator": d }`.
   - `expected_display`: `"a/b"` para fração (ex.: `"3/4"`) e `"w a/b"` para número misto (ex.: `"1 3/4"`).

2. **Forma canônica única (`canonical(num, den) -> Result<Answer>`):**
   - Toda operação com frações reduz o resultado racional positivo `num/den` (`num > 0`, `den > 0`) pela função pura `canonical(num, den)` em aritmética inteira exata:
     - Divide `num` e `den` por `g = gcd(num, den)`.
     - Se `den' == 1`: retorna `Answer::Integer(num')`.
     - Se `num' < den'`: retorna `Answer::Fraction { numerator: num', denominator: den' }`.
     - Se `num' > den'`: retorna `Answer::Mixed { whole: num' / den', numerator: num' % den', denominator: den' }`.

3. **Verificação detalhada (`check_answer_detailed`) e motivos de revisão:**
   - `AnswerVerdict::{ Correct, Incorrect(IncorrectReason) }` com `IncorrectReason ∈ { Wrong, NotSimplified, WrongFormat }`.
   - `check_answer(question, given) -> bool` permanece como wrapper (`matches!(check_answer_detailed(question, given), AnswerVerdict::Correct)`).
   - Parser defensivo (nunca entra em pânico): aceita `"n"`, `"a/b"` e `"w a/b"` após trim, normalização de espaços múltiplos e espaços ao redor de `"/"`; rejeita entrada vazia, letras, denominador `0`, `"//"`, sinais `+`/`-`, qualquer componente com mais de 6 dígitos e 3+ componentes.
   - Classificação quando o valor racional digitado equivale ao esperado (`num_given * den_exp == num_exp * den_given`):
     - Se a entrada coincide exatamente com a forma canônica esperada → `Correct`.
     - Se a entrada não está simplificada (ex.: `2/4` para `1/2`, `4/4` para `1`, `1 2/4` para `1 1/2`, `2/1` para `2`, `6/4` para `1 1/2`? Nota: `6/4` não está simplificada; quando `gcd(n, d) > 1` ou `d == 1` em fração/misto, ou numerador da parte fracionária `>= d` com `gcd > 1` → `NotSimplified`; quando fração imprópria já irredutível como `7/4` é digitada para o misto `1 3/4`, ou misto com parte própria/imprópria diferente do formato esperado mas irredutível → `WrongFormat`).
   - Apenas `Correct` conta como acerto. Quando `NotSimplified`, `"not_simplified"` é acrescentada às etiquetas gravadas em `attempt.error_tag`.
   - `ReviewItem` (Modo Tela) e `WorksheetReviewItem` (Modo Papel) ganham o campo aditivo `reason: Option<IncorrectReason>` para mensagens calmas na UI.

4. **Incremento do motor (`ENGINE_VERSION = 3`):**
   - `Track::Fractions` (`"fractions"`, 16 etapas, `track_bits = 6`) é adicionada ao catálogo unificado após `Track::Factors`, com pré-requisitos `factors >= 06`, `multiplication >= 05` e `division >= 03`.
   - As 38 etapas existentes (v1 e v2) mantêm saída bit-a-bit idêntica, validada pelos snapshots congelados `engine_v1_blocks.json` e `engine_v2_factors.json`; o novo snapshot `engine_v3_fractions.json` congela as 16 etapas de `fractions`.

5. **Renderização (`FractionText`) e entrada no frontend:**
   - Componente puramente de exibição `FractionText.svelte` converte tokens `"a/b"` em fração empilhada e `"w a/b"` (inteiro + espaço + fração não precedido de dígito ou `"/"`) em número misto empilhado, preservando operadores (`+`, `−`, `×`, `÷`, `=`) e lacuna `"__"` e expondo `aria-label` legível (`"3 sobre 4"`, `"1 e 3 sobre 4"`). Nunca decide acerto nem layout.
   - Campo único de resposta com teclas `"/"` e `"espaço"` no `NumericKeypad` exibidas exclusivamente quando `answer_kind ∈ { "fraction", "mixed" }`, acompanhado de prévia empilhada ao vivo e dica calma do formato.
   - Em impressão A4, a classe de densidade específica de `fractions` preserva exatamente 20 questões (2 colunas × 10 linhas) em 1 página A4 com mínimo de 40 mm de espaço de resposta.

## Consequências

- Nenhuma migração SQLite é necessária (`CURRENT_MAX_MIGRATION` segue em `4`), pois a migração `0004` já abriu o catálogo de trilhas e `items_json`/`expected_answer` aceitam os novos formatos aditivamente.
- Sem novas dependências Rust ou JS.
