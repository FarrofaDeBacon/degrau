# ADR-0016: Folhas de Nivelamento com Estilos de Impressão Mistos

- **Status:** Aceito
- **Data:** 2026-12-08
- **Fase:** Fase 15 — Contas Armadas e Chave de Divisão (`0.14.0`)

## Contexto

Inicialmente, a especificação da Fase 15 determinava que folhas de nivelamento (`kind = placement`) permanecessem sempre no estilo `horizontal` (em linha) para economizar papel. Na validação prática com folhas reais de nivelamento de Soma (`F-0094`) e Divisão (`F-0097`), constatou-se que resolver contas de 2 e 3 dígitos (`457 + 478`) ou divisões longas com resto (`902 ÷ 78`) em linha prejudica a criança justamente no momento de avaliar seu domínio real — na prova de nivelamento ela deve encontrar o mesmo formato visual que usará nas folhas de treino.

Ao mesmo tempo, é requisito inegociável de privacidade/regras de negócio que o DTO de impressão da folha do aluno (`PrintableWorksheet` / `PrintableQuestion` em `get_worksheet_for_print`) **nunca** exponha `stage_id` por questão, resposta, `expected_display` nem `error_tags`.

## Decisões

1. **Estilos mistos por questão no nivelamento sem expor `stage_id`:**
   - Em `crates/core/src/services/worksheets.rs::get_worksheet_for_print`, cada item do snapshot gravado em `items_json` (que já armazena `item.stage_id` internamente) deriva `parts: Option<PrintParts>` sempre que `levels::stage_print_style(&item.stage_id) != PrintStyle::Horizontal`, tanto em `WorksheetKind::Practice` quanto em `WorksheetKind::Placement`.
   - O DTO `PrintableQuestion` permanece **inalterado** (`position`, `prompt`, `answer_kind`, `layout`, `parts`), sem adicionar campos novos e **sem vazar `stage_id`, resposta ou `error_tags`**.
   - No frontend (`src/lib/print/print-style.ts`), o estilo visual de cada questão é inferido puramente de `parts` e dos dados já presentes na folha:
     - `parts == null` → `horizontal` (em linha);
     - `parts.operator === "÷"` → `long_division` (chave de divisão; caixa `"resto"` quando `answer_kind === "quotient_remainder"`);
     - `parts.operator` em `["+", "−", "×"]` → `stacked` (alinhamento pela vírgula quando `track === "decimals"` e operador `+`/`−`; alinhamento pela direita nos demais; classe `2×2` quando `operator === "×"` e ambos operandos têm `>= 2` dígitos).

2. **Paginação agrupada por estilo (`planMixedPrintPages`):**
   - `planMixedPrintPages` em `src/lib/print/plan-pages.ts` agrupa questões consecutivas do mesmo estilo em blocos (`horizontal`, `stacked`, `long_division`) e empacota blocos contíguos na mesma página A4 retrato sempre que couberem no orçamento útil da página (`238 mm` na página 1 com cabeçalho completo; `260 mm` nas páginas 2..N com cabeçalho compacto; linha horizontal `22 mm`, fileira armada/chave `44 mm` + `row-gap: 2 mm`, espaçamento entre seções `6 mm`).
   - Quando um bloco não cabe na página atual, abre-se uma nova página limpa, evitando misturar metade de um bloco de estilo entre duas páginas.
   - **Contagem de páginas A4 preservada em todas as 9 trilhas** (nenhuma trilha consome folhas extras em relação ao layout horizontal anterior):
     - **Soma (`addition`, 36 questões):** 2 páginas A4 (`16` em linha na pág. 1; `20` armadas na pág. 2).
     - **Subtração (`subtraction`, 36 questões):** 2 páginas A4 (`16` em linha na pág. 1; `20` armadas na pág. 2).
     - **Multiplicação (`multiplication`, 28 questões):** 2 páginas A4 (`20` em linha na pág. 1; `8` armadas na pág. 2).
     - **Divisão (`division`, 20 questões):** 1 página A4 (`4` em linha no topo + `16` na chave abaixo).
     - **Decimais (`decimals`, 64 questões):** 4 páginas A4 (`16` em linha; `20` armadas com vírgula alinhada; `8` em linha + `8` armadas alinhadas à direita; `12` em linha).
     - **Fatores, Frações, Porcentagem e Potências:** 100% em linha (paginação equilibrada via `planPrintPages`).

3. **Compatibilidade retroativa imediata:**
   - Como `parts` é derivado sob demanda do `items_json` já persistido no SQLite, folhas de nivelamento geradas anteriormente passam automaticamente a ser reimpressas com contas armadas e chave de divisão sem necessidade de migração ou regeneração.

## Consequências

- A regra anterior de páginas com contagens idênticas (`[18, 18]` em soma/subtração, `[14, 14]` em multiplicação) deixa de se aplicar a nivelamentos com estilos mistos, substituída pelo agrupamento limpo por estilo (`planMixedPrintPages`), mantendo a mesma quantidade total de páginas A4 por trilha.
- Zero migrações SQLite, zero alterações de contrato IPC e zero exposição de `stage_id`, gabarito ou `error_tags` no DTO de impressão.
