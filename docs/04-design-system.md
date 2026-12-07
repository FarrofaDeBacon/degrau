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
- **A5 em pé (`148 × 210 mm`)** para folhas de exercícios — a composição "2 páginas por folha" em A4 paisagem é delegada ao diálogo de impressão do sistema — e **A4 retrato (`210 × 297 mm`)** para gabarito, relatório do painel e folha de lembretes. Estritamente preto e branco, margens internas seguras (`10 mm` na página A5, `15 mm` nos documentos A4), fonte `16 pt` para as questões (nunca abaixo de `14 pt`) e uma coluna de linhas fixas por página A5.
- Cabeçalho completo estilo Kumon na página 1 de cada folha (`Degrau`, nome, data, etapa — omitida em nivelamento —, `"Início / Fim / Tempo total"`, código em caixa, `"Tempo-alvo: N min"` em folha de treino e caixa `"Acertos ___ / N"`); páginas seguintes com cabeçalho compacto de uma linha (`"Aluno • F-0001 • página p/N"`).
- Gabarito compacto em documento e página nomeada separados.
- Estilos em `@media print` com páginas nomeadas (`@page` com `margin: 0`), sem depender de cor ou de imagens de fundo.

### 4.1 Especificação Numérica de Impressão (Modo Papel — Pivô A5)
- **Papel, páginas nomeadas e margens**:
  - Folhas do aluno: `@page sheet { size: 148mm 210mm; margin: 0; }` (`148 × 210 mm`, A5 em pé) com padding interno de segurança de `10 mm` no contêiner `.print-page-sheet` (área útil `128 × 190 mm`).
  - Gabarito (`@page answerkey`) e relatório do painel (`@page report`): `size: A4 portrait; margin: 0;` com padding interno de `15 mm`.
  - Estritamente preto e branco (sem cores, sem fundos coloridos, sem imagens, apenas bordas finas).
  - Antes de `window.print()`, `document.title` é trocado temporariamente para `" "` e `history.replaceState` aponta para `"/"` (restaurados em `afterprint`), mitigando texto residual caso o diálogo nativo tenha cabeçalhos habilitados. A tela de prévia traz dica calma recolhível ("Como imprimir duas páginas por folha") orientando A4 + Paisagem + 2 páginas por folha + Margens Nenhuma + Escala 100% + desmarcar cabeçalhos e rodapés.
- **Paginação par equilibrada (`planPrintPages`)**:
  - Função pura `planPrintPages(questionCount) -> number[]` em `src/lib/print/plan-pages.ts`: `paginas = ceil(N / 10)`; se for ímpar, soma `1` (mínimo `2` páginas); distribui o resto nas primeiras páginas (diferença máxima de 1 questão entre páginas).
  - Toda folha (`F-xxxx`) possui número **par** de páginas para que a impressão "2 páginas por folha" em A4 paisagem coloque sempre duas páginas da mesma folha lado a lado. Exemplos: `20 => [10, 10]`; `28 => [7, 7, 7, 7]`; `32 => [8, 8, 8, 8]`; `36 => [9, 9, 9, 9]`; `48 => [8, 8, 8, 8, 8, 8]`; `64 => [8×8]`; `10 => [5, 5]`; `4 => [2, 2]`.
  - Altura fixa de linha (`grid-auto-rows`): `15 mm` padrão; `13 mm` na página 1 com caixa de `Exemplo` (`14 mm` de altura em largura total logo abaixo do cabeçalho completo); `14,5 mm` com fonte `14 pt` (uniforme nas demais páginas da mesma folha) quando há `Exemplo` + fração com lacuna empilhada (`__/d` ou `n/__`); `16,5 mm` (`16 pt`) em nivelamento com frações de lacuna empilhada (máximo 8 linhas/página). Tudo cabe em 1 página A5 (`10 × 15 mm = 150 mm + <= 30 mm` de cabeçalho `= 180 mm <= 190 mm`).
- **Cabeçalho estilo Kumon**:
  - **Página 1** (altura `<= 30 mm`): marca `"Degrau"`, `Aluno`, `Data` (`dd/mm/aaaa` local), nome da etapa (`stage.<track>.<nn>`, omitido em `placement` onde aparece `"Nivelamento — <trilha>"` + nota calma `"Pode parar quando ficar muito difícil."`), linha `"Início __:__  Fim __:__  Tempo total __ min"`, `"página 1/N"`, código em caixa (`F-0001`), `"Tempo-alvo: N min"` (somente treino quando presente no snapshot) e caixa `"Acertos ___ / N"`.
  - **Páginas 2..N** (altura `<= 10 mm`): cabeçalho compacto de uma linha `"Aluno • F-0001 • página p/N"`.
  - **Tempo-alvo**: calculado no core na criação da folha como `ceil(meta_efetiva_com_ritmo × question_count / 60)` minutos e persistido de forma aditiva em `target_seconds` no topo de `items_json` (snapshots antigos sem o campo continuam reimprimindo normalmente, omitindo o tempo-alvo).
- **Alinhamento por grade compartilhada (`subgrid`) em 128 mm úteis**:
  - Grade única por página: `[número: max-content, alinhado à direita, folga 3 mm até a conta]` `[conta: minmax(20 mm, max-content), máximo 70 mm, alinhada à direita junto ao "="]` `["=": 7 mm, centralizado]` `[linha de resposta: minmax(40 mm, 1fr), border-bottom]`, com `overflow: hidden` como rede de segurança. Divisão com resto mantém `=` na 3ª coluna e `____ r ____` na 4ª coluna.
  - Linhas `blank`: sem `=` e sem linha de resposta; enunciado ocupa `grid-column: 2 / -1` alinhado à esquerda.
- **Tipografia, frações e caixas de lacuna**:
  - Tipografia idêntica em todas as páginas: numeração `12 pt` (`font-weight: 600`), enunciado `16 pt` (`font-weight: 500`, nunca `< 14 pt`), cabeçalho `11 pt`, com `font-variant-numeric: tabular-nums`.
  - Algarismos do mesmo tamanho (`font-size: 1em`) entre inteiro, numerador e denominador na impressão e na tela; barra de fração de `0,3 mm` com folga de `1,5 mm` e entrelinha justa.
  - Toda lacuna `__` (numerador, denominador ou termo solto) vira uma caixa com borda fina de no mínimo `12 mm × 8 mm`, centralizada na barra quando em fração, com folga `>= 1,5 mm` da barra e margem lateral para não encostar em pontuação.
- **Trabalhos de impressão, prévia e reimpressão**:
  - Múltiplas folhas do mesmo pedido saem em um único trabalho de impressão (número par de páginas A5 por folha). O gabarito sai em trabalho separado em A4 retrato sem margem de navegador.
  - A prévia na tela renderiza exatamente o mesmo componente (`PrintableWorksheetDoc`) na proporção real `148 × 210 mm`; a reimpressão consome o snapshot gravado (`get_worksheet_for_print`) produzindo documento idêntico ao original.

## 5. Acessibilidade
Foco visível, navegação por teclado, contraste WCAG AA, rótulos claros.
