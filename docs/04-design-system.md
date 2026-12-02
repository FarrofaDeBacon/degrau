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

## 5. Acessibilidade
Foco visível, navegação por teclado, contraste WCAG AA, rótulos claros.
