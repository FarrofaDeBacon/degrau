# ADR-0014: Trilha de Potências e Raízes — Notação, Exibição de Expoente e Glifo de Raiz

- **Status:** Aceito
- **Data:** 2026-12-07
- **Fase:** Fase 13 — Potências e Raízes (`0.14.0`)

## Contexto

Com 8 trilhas já entregues (`addition`, `subtraction`, `multiplication`, `division`, `factors`, `fractions`, `decimals`, `percent` — 85 etapas), a Fase 13 introduz a 9ª trilha do currículo do 6º ano: **Potências e Raízes (`powers`, 12 etapas)**, todas com resposta inteira positiva. É necessário definir a notação simbólica nos prompts, a exibição visual de expoentes sobrescritos (`<sup>`) sem inflar a altura de linha nas folhas A4, a leitura acessível (`aria-label`), a garantia offline do glifo `√` (`U+221A`) na fonte embutida do app sem novas dependências nem acesso à rede, e a preservação bit-a-bit das 85 etapas existentes (goldens `v1` a `v5`).

## Decisões

1. **Reuso integral do formato `integer` e dos componentes de entrada existentes:**
   - Todas as 12 etapas de `powers` retornam `Answer::Integer` positivo (`AnswerKind::Integer`, `QuestionLayout::Equation`).
   - Nenhum formato de resposta novo, nenhum componente de entrada novo, nenhuma migração SQLite (`CURRENT_MAX_MIGRATION = 4`) e nenhuma dependência nova (Rust ou JS).

2. **Notação simbólica nos prompts e generalização do parser visual (`FractionText`):**
   - Prompts são 100% simbólicos (sem palavras): `"n^k"` em ASCII para potências, `"√n"` e `"√(expressão)"` para raiz quadrada (`U+221A`), mantendo os operadores existentes `+`, `−` (`U+2212`) e `×` (`U+00D7`).
   - A forma `"n^k"` existe apenas no texto do prompt; `src/lib/ui/fraction-parser.ts` e `src/lib/ui/FractionText.svelte` são generalizados (puramente para exibição, sem decidir acerto nem layout) para:
     - renderizar `^k` imediatamente após número como `<sup class="math-exp">k</sup>` (com `line-height: 0`, `font-size: 0.72em`, `vertical-align: baseline`, `position: relative; top: -0.45em` para nunca aumentar a altura de linha nas folhas A4);
     - preservar `"√"` como glifo visível e exibir frações, decimais, porcentagens e lacunas sem regressão;
     - gerar `aria-label` natural em pt-BR: `^2` → `"ao quadrado"`, `^3` → `"ao cubo"`, `^k` (`k ≠ 2, 3`) → `"elevado a k"`, `√n` → `"raiz quadrada de n"`, `√(a^2 + b^2)` → `"raiz quadrada de a ao quadrado mais b ao quadrado"`.
   - O mesmo componente cobre todas as 8 superfícies: tela de bloco, nivelamento, revisão, folha A4, gabarito, caixa `Exemplo`, relatório imprimível e Painel dos Pais (top contas e detalhe de bloco).

3. **Glifo `√` (`U+221A`) embutido localmente (`static/fonts/degrau-math.ttf`):**
   - Na auditoria da Fase 13, verificou-se que o app utilizava apenas a pilha de fontes do sistema (`--font-sans` em `src/app.css`), sem arquivo de fonte embutida em `static/`.
   - Para garantir que o glifo `√` (`U+221A`) renderize de forma determinística e sem fallback de fonte do sistema em Windows, Linux e PDF A4 — sem adicionar dependências nem carregar nada da rede — foi incluído um arquivo TrueType local mínimo e original (`static/fonts/degrau-math.ttf`, ~1 KB) contendo exclusivamente o glifo `U+221A`, declarado via `@font-face` (`font-family: "DegrauMath"`, `unicode-range: U+221A`) no início de `--font-sans` e compatível com a CSP existente (`font-src 'self'`).
   - Os demais caracteres permanecem com a pilha tipográfica nativa sem alteração visual. Validado em E2E via `document.fonts.check` na família `"DegrauMath"` com o texto `"√"` e verificação de renderização sem fallback.

4. **Incremento do motor (`ENGINE_VERSION = 6`) e catálogo unificado:**
   - `Track::Powers` (`"powers"`, 12 etapas, `track_bits = 9`) é adicionada ao catálogo após `Track::Percent` (total: **9 trilhas / 97 etapas**).
   - Pré-requisitos: `multiplication >= 06` e `division >= 03` (com liberação manual pelos pais no Painel).
   - Metas iniciais de tempo (s/questão): `01..05=12`, `06=20`, `07=12`, `08=12`, `09=20`, `10..12=35`.
   - Quatro etiquetas novas no Painel dos Pais (`pt-BR.json`): `power`, `root`, `order_ops` e `pythagoras`.
   - As 85 etapas anteriores (`v1` a `v5`) permanecem bit-a-bit idênticas; `engine_v6_powers.json` congela as 12 etapas de `powers`.

## Consequências

- **Zero migrações SQLite**, **zero dependências novas** e `capabilities/default.json` mantido em `["core:default"]`.
- Exibição tipográfica consistente de potências (`6²`) e raízes (`√49`, `√(3² + 4²)`) em tela, revisão, painel e folhas A4 de 1 página exata.
