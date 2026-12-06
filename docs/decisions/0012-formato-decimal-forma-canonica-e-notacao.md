# ADR-0012: Formato de Resposta Decimal, Forma Canônica e Notação

- **Status:** Aceito
- **Data:** 2026-12-06
- **Fase:** Fase 11 — Decimais (`0.12.0`)

## Contexto

Com a introdução da 7ª trilha — **Decimais (`decimals`, 16 etapas)** — o Degrau passa a operar números decimais exatos (até 3 casas decimais nos resultados e operandos sem float), além de inteiros, quociente/resto, frações e números mistos. É necessário garantir aritmética exata em inteiros (sem ponto flutuante IEEE-754), notação brasileira consistente com vírgula (`3,45`), forma canônica única sem zeros à direita, aceitação tolerante na digitação (vírgula ou ponto, `",5"`, zeros à direita/esquerda) sem misturar frações como resposta decimal, e preservação 100% bit-a-bit das 54 etapas anteriores (v1, v2 e v3) sem nenhuma migração de banco.

## Decisões

1. **Representação exata em inteiros (`Answer::Decimal`, `AnswerKind::Decimal`, `SnapshotAnswer::Decimal` — aditivo, sem migração):**
   - `Answer` ganha `Decimal { units: i64, scale: u8 }`, representando o valor racional decimal `units / 10^scale` em aritmética inteira exata (`i64`/`i128` internamente; **nunca** `f32`/`f64`).
   - Forma canônica invariante: `scale >= 1`, `units > 0` e `units % 10 != 0` (sem zeros à direita na parte decimal). Sempre que o valor for inteiro (`scale == 0` após redução), a forma canônica é `Answer::Integer(v)`.
   - `AnswerKind` no DTO ganha `"decimal"`.
   - `SnapshotAnswer` em `worksheet.items_json` ganha `{ "kind": "decimal", "units": n, "scale": s }`.
   - `expected_display` (e `Display` de `Answer::Decimal`) formata exclusivamente com **vírgula** (`","`) e com zero inicial quando `< 1` (ex.: `"3,45"`, `"0,7"`, `"0,07"`).

2. **Normalizador canônico único (`canonical_decimal(units: i64, scale: u8) -> Result<Answer>`):**
   - Valida `units > 0` (e `scale <= 9`).
   - Enquanto `scale > 0 && units % 10 == 0`: divide `units` por `10` e decrementa `scale`.
   - Se `scale == 0`: retorna `Answer::Integer(units)`.
   - Caso contrário: retorna `Answer::Decimal { units, scale }`.

3. **Notação de prompts:**
   - Prompts da trilha `decimals` usam **vírgula** como separador decimal (`"0,7"`, nunca `",7"` nem `"0.7"`) e operadores `+`, `−`, `×`, `÷`.
   - Nenhum operando tem zero à direita na parte decimal (último dígito decimal diferente de `0`), salvo quando a etapa especificar explicitamente o contrário.

4. **Verificação defensiva (`check_answer` / `check_answer_detailed`):**
   - Quando o esperado é `Answer::Decimal` ou `Answer::Integer` (em qualquer etapa):
     - Aceita entradas inteiras (`"123"`) e decimais com vírgula (`"1,25"`) ou ponto (`"1.25"`, normalizado internamente), forma sem zero inicial (`",5"` / `".5"` equivale a `"0,5"`), zeros à direita (`"0,50"`, `"2,0"`) e zeros à esquerda (`"00,5"`).
     - Valor numericamente igual (comparação exata via multiplicação cruzada por potências de 10 em `i128`, sem float) ⇒ **`AnswerVerdict::Correct`**. **Não existe `NotSimplified` para decimais.**
     - Rejeita sem `panic` (retornando `Incorrect(Wrong)`): entrada vazia, letras, separador no final (`"5,"` ou `"5."`), dois separadores (`"1,2,3"` ou `"1,2.3"`), sinais (`+`/`-`), espaços internos (`"1 2"`), frações (`"1/2"` **não** é aceita quando o esperado é decimal ⇒ `Wrong`; e quando o esperado é inteiro em etapas de frações continua valendo o comportamento da ADR-0011 para `"4/4"` ⇒ `NotSimplified` apenas se houver `"/"`), ou mais de **9 dígitos no total** (excluindo o separador).
   - Nota de coerência: para `Answer::Integer` de etapas de `decimals` (ex.: `0,5 + 0,5 = 1`, `1,25 + 0,75 = 2`), digitar `"2,0"` ou `"2.00"` equivale numericamente a `2` e retorna `Correct`.

5. **Incremento do motor (`ENGINE_VERSION = 4`) e catálogo de trilhas:**
   - `Track::Decimals` (`"decimals"`, 16 etapas, `track_bits = 7`) é adicionada ao catálogo unificado após `Track::Fractions`.
   - Pré-requisitos: `addition >= 07`, `subtraction >= 07`, `multiplication >= 06`, `division >= 03` (com liberação manual pelos pais já existente).
   - As 54 etapas existentes (v1: 30, v2: 8, v3: 16) permanecem bit-a-bit idênticas, comprovadas pelos snapshots congelados `engine_v1_blocks.json`, `engine_v2_factors.json` e `engine_v3_fractions.json`; o novo snapshot `engine_v4_decimals.json` congela as 16 etapas de `decimals`.

6. **Frontend e Impressão A4:**
   - Campo único aceita dígitos e no máximo **um** separador (vírgula ou ponto, exibindo ponto imediatamente como vírgula).
   - `NumericKeypad` exibe a tecla `","` **somente** quando `answer_kind === "decimal"`.
   - Rótulo calmo `"Escreva com vírgula"` para `answer_kind === "decimal"`; nas etapas `decimals.01` e `decimals.02` (resposta `integer`, layout `blank`), usa o rótulo comum de inteiro.
   - `FractionText` continua renderizando `"__/10"` e `"__/100"` como fração empilhada com lacuna e **nunca** altera números decimais com vírgula.
   - Revisão calma: nenhuma mensagem de "simplificar" aparece para respostas decimais.
   - Folha A4 P&B preserva 20 questões (2 colunas × 10 linhas) em exatamente 1 página, com caixa `Exemplo` P&B usando os 16 textos oficiais.

## Consequências

- **Zero migrações SQLite** (`CURRENT_MAX_MIGRATION` permanece em `4`).
- **Zero dependências novas** (Rust ou JS) e `capabilities/default.json` mantido em `["core:default"]`.
- Aritmética 100% determinística e livre de erros de arredondamento de ponto flutuante.
