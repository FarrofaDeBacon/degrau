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
- A4 paisagem (`297 × 210 mm`) para folhas de exercícios e A4 retrato (`210 × 297 mm`) para gabarito e relatório do painel, estritamente preto e branco, margens seguras internas (`12 mm` na folha, `15 mm` no gabarito e relatório), fonte `16 pt` para as questões (nunca abaixo de `14 pt`), linhas/espaço generoso para escrever, duas metades lado a lado com divisória central tracejada.
- Cabeçalho completo estilo Kumon em cada folha física: marca "Degrau", nome, data, etapa (omitida em nivelamento), "Início / Fim / Tempo total", código em caixa, "folha x/y" quando houver múltiplas folhas, "Tempo-alvo: N min" (folha de treino) e caixa "Acertos ___ / N".
- Gabarito compacto, em documento e página nomeada separados.
- Estilos em `@media print` com páginas nomeadas (`@page` com `margin: 0`), sem depender de cor ou de imagens de fundo.

### 4.1 Especificação Numérica de Impressão (Modo Papel)
- **Papel, páginas nomeadas e margens**:
  - Folhas do aluno: `@page sheet { size: A4 landscape; margin: 0; }` (`297 × 210 mm`) com padding interno de segurança de `12 mm` no contêiner `.print-page-sheet`.
  - Gabarito (`@page answerkey`) e relatório do painel (`@page report`): `size: A4 portrait; margin: 0;` com padding interno de `15 mm`.
  - O `margin: 0` em `@page` elimina cabeçalhos e rodapés automáticos do navegador/WebView2.
  - Estritamente preto e branco (sem cores, sem fundos coloridos, sem imagens, apenas bordas finas).
- **Estrutura de duas metades e paginação equilibrada (`planPrintSheets`)**:
  - Cada folha física paisagem possui duas metades lado a lado (equivalentes a duas A5), separadas por um traço tracejado vertical central (`0,4 mm`).
  - Distribuição pela função pura `planPrintSheets(questionCount)` em `src/lib/print/plan-sheets.ts`: `folhas = ceil(N / 20)`, distribuindo o resto nas primeiras folhas (diferença máxima de 1 questão entre folhas), e em cada folha `esquerda = ceil(por_folha / 2)` e `direita = restante`. Exemplos: `20 => 1 folha (10/10)`; `36 => 2 folhas (9/9)`; `28 => 2 folhas (7/7)`; `32 => 2 folhas (8/8)`; `64 => 4 folhas (8/8)`; `4 => 1 folha (2/2)`.
  - Altura fixa de linha (`grid-auto-rows`): `15 mm` padrão; `13 mm` quando houver caixa de Exemplo (`14 mm` de altura em largura total logo abaixo do cabeçalho); `14,8 mm` com fonte `14 pt` quando houver caixa de Exemplo combinada com frações de lacuna empilhada (`__/d` ou `n/__`); `16,5 mm` (em `16 pt`) em nivelamento com frações de lacuna empilhada (máximo 8 linhas por metade). Sem esticar quando houver menos linhas; cada folha física cabe em exatamente 1 página A4 paisagem.
- **Cabeçalho estilo Kumon (repetido completo em toda folha física)**:
  - **Esquerda**: marca `"Degrau"`, `Aluno`, `Data` (`dd/mm/aaaa` local), nome da etapa (`stage.<track>.<nn>`, omitido em `placement` onde aparece `"Nivelamento — <trilha>"` acompanhado da nota calma `"Pode parar quando ficar muito difícil."`) e linha `"Início __:__  Fim __:__  Tempo total __ min"`.
  - **Direita**: `"folha x/y"` (quando `total > 1`), `"Tempo-alvo: N min"` (somente folha de treino quando `target_minutes` estiver presente no snapshot), código em caixa (`F-0002`) e caixa `"Acertos ___ / 20"` (nivelamento: `"Acertos ___ / N"`).
  - **Tempo-alvo**: calculado no core na criação da folha como `ceil(meta_efetiva_com_ritmo × question_count / 60)` minutos e persistido de forma aditiva em `target_seconds` no topo de `items_json` (snapshots antigos sem o campo continuam reimprimindo normalmente, omitindo o tempo-alvo).
- **Alinhamento por grade fixa**:
  - Linhas de equação: `[número: 9 mm, alinhado à direita]` `[conta: 56 mm, alinhada à direita, nowrap]` `["=": 7 mm, centralizado]` `[linha de resposta: minmax(40 mm, 1fr), border-bottom]` com `column-gap: 2 mm` e `overflow: hidden` como rede de segurança. Divisão com resto mantém `=` na 3ª coluna e `____ r ____` na 4ª coluna.
  - Linhas `blank`: sem `=` e sem linha de resposta; grade `[número: 9 mm]` `[enunciado: minmax(0, 1fr), alinhado à esquerda]`.
- **Tipografia, frações e caixas de lacuna**:
  - Tipografia idêntica em todas as folhas e metades: numeração `12 pt` (`font-weight: 600`), enunciado `16 pt` (`font-weight: 500`, nunca `< 14 pt`), cabeçalho `11 pt`, com `font-variant-numeric: tabular-nums`.
  - Algarismos do mesmo tamanho (`font-size: 1em`) entre inteiro, numerador e denominador na impressão e na tela; barra de fração de `0,3 mm` com folga de `1,5 mm` e entrelinha justa.
  - Toda lacuna `__` (numerador, denominador ou termo solto) vira uma caixa com borda fina de no mínimo `12 mm × 8 mm`, centralizada na barra quando em fração, com folga `>= 1,5 mm` da barra e margem lateral para não encostar em pontuação.
- **Trabalhos de impressão, prévia e reimpressão**:
  - Múltiplas folhas do mesmo pedido saem em um único trabalho de impressão (uma página paisagem por folha física). O gabarito sai em trabalho separado em A4 retrato sem margem de navegador.
  - A prévia na tela renderiza exatamente o mesmo componente (`PrintableWorksheetDoc`) na proporção real `297 × 210 mm`; a reimpressão consome o snapshot gravado (`get_worksheet_for_print`) produzindo documento idêntico ao original.

## 5. Acessibilidade
Foco visível, navegação por teclado, contraste WCAG AA, rótulos claros.
