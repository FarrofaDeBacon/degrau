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
- A4, margens seguras (≥ 12 mm), preto e branco, fonte ≥ 14 pt para as questões, linhas/espaço generoso para escrever, 2 colunas.
- Cabeçalho: nome, data, etapa, ID da folha, "início / fim / tempo total".
- Gabarito compacto, em página separada.
- Estilos em `@media print`, sem depender de cor ou de imagens de fundo.

### 4.1 Especificação Numérica de Impressão (Modo Papel)
- **Papel e margens**: A4 retrato (`@page { size: A4 portrait; margin: 15mm; }`), estritamente preto e branco (sem cores, sem fundos coloridos, sem imagens, apenas bordas finas).
- **Paginação por dados**: cada página contém até 20 questões distribuídas em 2 colunas de 10 linhas (coluna esquerda `1..10`, coluna direita `11..20`), sem quebra de página no meio de uma questão. Folha de treino = 1 página; folha de nivelamento = `ceil(N / 20)` páginas.
- **Cabeçalho da 1ª página**: marca "Degrau", nome do aluno, data de criação (`dd/mm/aaaa` local), nome da etapa (`stage.<track>.<nn>`, omitido em `placement`), código da folha em destaque (ex.: `F-0042`) e linha de tempo `"Início ___:___  Fim ___:___  Tempo total ___ min"`.
- **Páginas seguintes**: cabeçalho compacto `"<nome> • <código> • página x/y"`.
- **Tipografia e espaço de escrita**: questões em `16pt`, numeração em `12pt`, cabeçalho em `11pt`; espaço mínimo de `40mm` por resposta; divisão com resto (`quotient_remainder`) utiliza `"= ____ r ____"`.
- **Trabalhos de impressão**: múltiplas folhas do mesmo pedido saem em um único trabalho de impressão (uma página por folha via quebra de página); o gabarito sai em trabalho separado em documento A4 compacto contendo código, etapa (incluindo nome da etapa por grupo de 4 em `placement`) e respostas numeradas em colunas.
- **Prévia e reimpressão**: a prévia na tela renderiza exatamente a mesma marcação usada no `@media print` (`window.print()`); a reimpressão consome o snapshot gravado (`get_worksheet_for_print`) produzindo documento idêntico ao original.

## 5. Acessibilidade
Foco visível, navegação por teclado, contraste WCAG AA, rótulos claros.
