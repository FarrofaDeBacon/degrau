# 04 - Design System: Degrau

## 1. Tokens

- Tokens CSS em OKLCH, variáveis semânticas (`--color-surface`, `--color-text`, `--color-primary`, `--color-success`, `--color-info`, `--radius-md`, `--space-*`). Nenhum valor hardcoded em componentes (`check-no-hardcoded-colors.js`).
- Temas claro e escuro via `mode-watcher`; respeitar `prefers-reduced-motion`.
- Fontes embutidas (sem CDN), legíveis e grandes.

## 2. Diretrizes para Interface Infantil

- Uma questão por tela, com tipografia grande e muito espaço.
- Teclado numérico físico como entrada principal; Enter confirma; botão na tela também.
- Feedback de acerto: sutil e positivo. Feedback de erro: neutro (mostra a resposta certa com texto calmo), **sem vermelho agressivo, sem som de falha, sem "errado!"**.
- Barra de progresso do bloco (ex.: 7/20), sem cronômetro gigante e ansiogênico; o tempo é registrado, mas discreto.
- Textos curtos, vocabulário simples.

## 3. Componentes Base
Button, Input numérico, Card, Badge, Dialog, Toast, Barra de progresso, Teclado numérico, Estados (vazio, carregando, erro).

## 4. Impressão
- **A4 em pé (`210 × 297 mm`, padrão nativo de impressora)** para folhas de exercícios (20 questões completas por folha A4), gabarito, relatório do painel e folha de lembretes (ADR-0015). Estritamente preto e branco, margens internas seguras (`10 mm` na folha de exercícios, `15 mm` no gabarito, relatório e lembretes), fonte `16 pt` para as questões, 2 colunas × 10 linhas em contas em linha e 4 colunas × 5 linhas em contas armadas e chave de divisão.
- Cabeçalho completo estilo Kumon na página 1 de cada folha (`Degrau`, nome, data, etapa — omitida em nivelamento —, `"Início / Fim / Tempo total"`, código em caixa, `"Tempo-alvo: N min"` em folha de treino e caixa `"Acertos ___ / N"`); páginas seguintes (em nivelamentos multi-página) com cabeçalho compacto de uma linha (`"Aluno • F-0001 • página p/N"`).
- Gabarito compacto em documento e página nomeada separados.
- Estilos em `@media print` com páginas nomeadas (`@page` com `margin: 0`), sem depender de cor ou de imagens de fundo.

### 4.1 Especificação Numérica de Impressão (Modo Papel — A4 Retrato)
- **Papel, páginas nomeadas e margens**:
  - Folhas do aluno: `@page sheet { size: A4 portrait; margin: 0; }` (`210 × 297 mm`, A4 em pé) com padding interno de segurança de `10 mm` no contêiner `.print-page-sheet` (área útil `190 × 277 mm`).
  - Gabarito (`@page answerkey`), relatório do painel (`@page report`) e lembretes (`@page reminders`): `size: A4 portrait; margin: 0;` com padding interno de `15 mm`.
  - Estritamente preto e branco (sem cores, sem fundos coloridos, sem imagens, apenas bordas finas).
  - Antes de `window.print()`, `document.title` é trocado temporariamente para espaço inquebrável (`"\u00A0"`) e `history.replaceState` aponta para `"/"` (restaurados em `afterprint`), evitando que o Edge exiba a URL no lugar do título caso cabeçalhos do navegador estejam habilitados. A tela de prévia traz dica calma recolhível: *"A4, Retrato, Escala 100%, Margens Nenhuma, e desmarque 'Cabeçalhos e rodapés'."*
- **Paginação (`planPrintPages` e `planMixedPrintPages`, ADR-0015 e ADR-0016)**:
  - Para folhas homogêneas (treino e nivelamentos 100% em linha), `planPrintPages(questionCount, maxPerPage = 20) -> number[]` em `src/lib/print/plan-pages.ts` distribui equilibradamente em `ceil(N / maxPerPage)` páginas A4 (diferença máxima de 1 questão entre páginas): `20 => [20]` (**1 folha A4**), `32 => [16, 16]`, `48 => [16, 16, 16]`, `60 => [20, 20, 20]`, `64 => [16, 16, 16, 16]`.
  - Para folhas de nivelamento com estilos mistos (`addition`, `subtraction`, `multiplication`, `division`, `decimals`), `planMixedPrintPages` agrupa blocos consecutivos por estilo (`horizontal`, `stacked`, `long_division`) em páginas A4 retrato mantendo o total de folhas de cada trilha (Soma/Subtração: `16` em linha + `20` armadas em 2 páginas; Multiplicação: `20` em linha + `8` armadas em 2 páginas; Divisão: `4` em linha + `16` na chave em 1 página; Decimais: 4 páginas).
  - Altura fixa de linha horizontal (`grid-auto-rows`): `22 mm` padrão (`20,5 mm` com caixa `Exemplo` de `14 mm` na página 1). Respiro abaixo do cabeçalho completo: `8 mm` sem exemplo (`3,5 mm` + exemplo `14 mm` + `5,5 mm` com exemplo); `6 mm` abaixo do cabeçalho compacto. Todas as 97 etapas mantêm `16 pt` integral sem redução de fonte e sem estouro.
- **Cabeçalho estilo Kumon**:
  - **Página 1** (altura `<= 30 mm`): marca `"Degrau"`, `Aluno`, `Data` (`dd/mm/aaaa` local), nome da etapa (`stage.<track>.<nn>`, omitido em `placement` onde aparece `"Nivelamento — <trilha>"` + nota calma `"Pode parar quando ficar muito difícil."`), linha `"Início __:__  Fim __:__  Tempo total __ min"`, `"página 1/N"` quando multi-página, código em caixa (`F-0001`), `"Tempo-alvo: N min"` (somente treino quando presente no snapshot) e caixa `"Acertos ___ / N"`.
  - **Páginas 2..N** (altura `<= 10 mm`): cabeçalho compacto de uma linha `"Aluno • F-0001 • página p/N"`.
  - **Tempo-alvo**: calculado no core na criação da folha como `ceil(meta_efetiva_com_ritmo × question_count / 60)` minutos e persistido de forma aditiva em `target_seconds` no topo de `items_json` (snapshots antigos sem o campo continuam reimprimindo normalmente, omitindo o tempo-alvo).
- **Alinhamento por grade compartilhada (`subgrid`) em 2 colunas de 91 mm (`column-gap: 8 mm`)**:
  - Em cada coluna: `[número: max-content, alinhado à direita, folga 2,5 mm até a conta]` `[conta: minmax(18 mm, max-content), máximo 48 mm, alinhada à direita junto ao "="]` `["=": 6 mm, centralizado]` `[linha de resposta: minmax(28 mm, 1fr), border-bottom]`, com `overflow: hidden` como rede de segurança. Divisão com resto mantém `=` na 3ª coluna e `____ r ____` na 4ª coluna.
  - Linhas `blank`: sem `=` e sem linha de resposta; enunciado ocupa `grid-column: 2 / -1` alinhado à esquerda (`82 mm` úteis).
- **Tipografia, frações e caixas de lacuna**:
  - Tipografia idêntica em todas as páginas: numeração `12 pt` (`font-weight: 600`), enunciado `16 pt` (`font-weight: 500`), cabeçalho `11 pt`, com `font-variant-numeric: tabular-nums`.
  - Algarismos do mesmo tamanho (`font-size: 1em`) entre inteiro, numerador e denominador na impressão e na tela; barra de fração de `0,3 mm` com folga de `1,5 mm` e entrelinha justa.
  - Toda lacuna `__` (numerador, denominador ou termo solto) vira uma caixa com borda fina de no mínimo `12 mm × 8 mm`, centralizada na barra quando em fração, com folga `>= 1,5 mm` da barra e margem lateral para não encostar em pontuação.
- **Trabalhos de impressão, prévia e reimpressão**:
  - Múltiplas folhas do mesmo pedido saem em um único trabalho de impressão (1 página A4 por folha de treino). O gabarito sai em trabalho separado em A4 retrato sem margem de navegador.
  - A prévia na tela renderiza exatamente o mesmo componente (`PrintableWorksheetDoc`) na proporção real `210 × 297 mm`; a reimpressão consome o snapshot gravado (`get_worksheet_for_print`) produzindo documento idêntico ao original.

### 4.2 Estilos de Impressão (Fase 15 — Contas Armadas e Chave de Divisão)
- **Escopo estrito:** aplica-se à impressão de folhas de treino (`kind = practice`) e folhas de nivelamento (`kind = placement`, com seções mistas por etapa via `planMixedPrintPages`, ADR-0016). Tela do bloco, correção, gabarito (lista numerada), motor e snapshots permanecem inalterados.
- **Mapeamento oficial por etapa (`list_track_catalog` → `stages[].print_style`, 97 etapas):**

| Trilha | `horizontal` | `stacked` (armada) | `long_division` (chave) |
| :--- | :--- | :--- | :--- |
| `addition` (9) | `01..04` | `05..09` | — |
| `subtraction` (9) | `01..04` | `05..09` | — |
| `multiplication` (7) | `01..05` | `06..07` | — |
| `division` (5) | `01` | — | `02..05` (`03`, `05` com caixa `"resto"`) |
| `decimals` (16) | `01..04`, `10..11`, `14..16` | `05..09` (vírgulas alinhadas), `12..13` (alinhada à direita) | — |
| `factors` (8), `fractions` (16), `percent` (15), `powers` (12) | todas | — | — |

- **Derivação pura (`print_parts(stage_id, prompt)` no core):** deriva `{ operator, operands }` diretamente do prompt gravado no snapshot (funciona inclusive para folhas já existentes sem alterar `items_json`). Em `stacked`, o operando com mais algarismos vai em cima (empate: ordem do prompt) para `+` e `×`; em `−`, o minuendo fica sempre em cima. Em `long_division`, `operands = [dividendo, divisor]`.
- **Grades por folha A4 retrato (`190 × 276,5 mm` úteis, `questions_per_page = 20` — 1 única folha A4 por bloco de treino de 20 questões):**
  - **`horizontal`**: 2 colunas × 10 linhas (conforme §4.1; 1 folha A4 para 20 questões).
  - **`stacked` (todas as 19 etapas, inclusive multiplicação 2×2 `multiplication.07` e `decimals.13`):** **4 colunas × 5 linhas** (`column-gap: 4 mm`, `row-gap: 2 mm`, 20 contas em **1 única folha A4**). Número da questão (`10,5 pt`) no canto superior esquerdo; algarismos em `16 pt tabular-nums` alinhados à direita; operador à esquerda do segundo operando; risco horizontal de `0,4 mm` sob o segundo operando; espaço livre de resposta abaixo do risco `>= 32 mm` (`>= 28 mm` garantido inclusive em `multiplication.07` e em `decimals.13` com caixa `Exemplo` de `14 mm` na mesma folha).
  - **Decimais `stacked` `05..09`:** grade de 4 colunas compartilhadas (`[operador] [parte inteira à direita] [vírgula] [parte decimal à esquerda]`), alinhando a vírgula na mesma coluna `x` entre operandos; operandos inteiros (ex.: `3 − 0,4` em `decimals.08`) exibem somente a parte inteira alinhada às unidades, sem acrescentar zeros. Em `decimals.12..13`, o alinhamento é pela direita (sem alinhar vírgulas).
  - **`long_division` (`division.02..05`):** **4 colunas × 5 linhas** (`column-gap: 4 mm`, `row-gap: 2 mm`, 20 divisões em **1 única folha A4**). Chave no padrão brasileiro: dividendo à esquerda (`16 pt`), barra vertical e traço sob o divisor (`0,45 mm`), área do quociente `>= 14 × 8 mm` abaixo do divisor, espaço livre `>= 35 mm` (`>> 22 mm`) abaixo do dividendo para as subtrações sucessivas; em `division.03` e `division.05`, caixinha rotulada `"resto"` (`9 pt`, `>= 10 × 7 mm`) abaixo da chave.

### 4.3 Folha de Lembretes (Fase 16)
- **Papel e margens:** `@page reminders { size: A4 portrait; margin: 0; }` com padding interno de `15 mm` em `.print-page-reminders`, estritamente preto e branco (`RemindersDoc.svelte`).
- **Conteúdo e paginação:** lista nome (`stage.<track>.<nn>`) e exemplo (`stage.<track>.<nn>.example`) de cada etapa da trilha via i18n, renderizando frações, caixas de lacuna, expoentes sobrescritos e raízes pelo `FractionText`. Até **8 etapas por página** e no máximo **2 páginas por trilha** (`factors`: 1 página com 8; `powers`: 2 páginas com 6+6; `percent`: 2 páginas com 8+7; `fractions` e `decimals`: 2 páginas com 8+8). Não inclui nenhuma resposta além dos exemplos.
- **Decisão para trilhas sem exemplos:** as 4 trilhas básicas (`addition`, `subtraction`, `multiplication`, `division`) não possuem cartões de exemplo no i18n; por isso, **não** exibem o botão `"Imprimir lembretes"` nem em *Gerar folhas* nem em *Ponto de partida*.

## 5. Acessibilidade
Foco visível, navegação por teclado, contraste WCAG AA, rótulos claros.
