# ADR-0015: Folha Impressa em A4 Retrato

- **Status:** Aceito
- **Data:** 2026-12-08
- **Fase:** Fase 14 — Impressão A4 Retrato (`0.14.0`)

## Contexto

Durante o desenvolvimento da Fase 14, testou-se inicialmente o formato **A5 em pé (`148 × 210 mm`, 10 questões por página, número par de páginas)** com a orientação de imprimir em **A4 Paisagem + 2 páginas por folha** no diálogo de impressão do Windows WebView2 (Edge).

Na validação real em impressora/PDF no Windows WebView2, foram observados dois defeitos estruturais:
1. **Encolhimento duplo (bloqueante):** ao configurar `Papel: A4` e `Páginas por folha: 2`, o WebView2 sobrescreve `@page { size: 148mm 210mm; }`, renderiza o bloco A5 dentro de uma página A4 inteira com grandes margens brancas e então reduz a folha inteira por `0,707×`, produzindo um bloco ~A6 (`~104 × 148 mm`) cercado de bordas vazias.
2. **Fallback de título para URL no Edge:** definir `document.title = " "` (espaço ASCII) faz o Chromium aparar o título para vazio e imprimir a URL (`tauri.localhost/worksheets?tab=generate`) no cabeçalho quando *"Cabeçalhos e rodapés"* está marcado.

Após revisão visual com o dono do projeto (`"tanto faz o que ficar melhor"`), optou-se por adotar **A4 Retrato cheio (`210 × 297 mm`)** como formato nativo único para todas as folhas do Degrau.

## Decisões

1. **Formato único A4 Retrato (`210 × 297 mm`):**
   - `@page sheet { size: A4 portrait; margin: 0; }` com padding interno de segurança de `10 mm` em `.print-page-sheet` (`height: 296.5mm`, área útil `190 × 276,5 mm`).
   - Gabarito (`@page answerkey`), relatório do painel (`@page report`) e folha de lembretes (`@page reminders`) seguem o mesmo padrão `size: A4 portrait; margin: 0;` com padding interno de `15 mm`.
   - Elimina completamente a necessidade de configurar *Paisagem* ou *2 páginas por folha* no diálogo de impressão: basta o padrão **A4, Retrato, Escala 100%, Margens Nenhuma** e desmarcar **"Cabeçalhos e rodapés"**.

2. **Geometria e medidas da folha A4 Retrato:**
   - **Cabeçalho estilo Kumon (página 1, altura `<= 30 mm`):** marca `"Degrau"`, `Aluno`, `Data`, `Etapa` (omitida em nivelamento), linha `"Início __:__  Fim __:__  Tempo total __ min"`, código em caixa (`F-0001`), `"Tempo-alvo: N min"` (treino) e caixa `"Acertos ___ / N"`. Margem inferior de **`8 mm`** antes das questões (ou `3,5 mm` + caixa `Exemplo` de `14 mm` + `5,5 mm` quando há exemplo).
   - **Cabeçalho compacto (páginas 2..N, altura `<= 10 mm`):** uma linha `"Aluno • F-0001 • página p/N"` com margem inferior de **`6 mm`**.
   - **Contas em linha (`horizontal`):** **2 colunas × 10 linhas = 20 questões em 1 folha A4** (`91 mm` por coluna, `column-gap: 8 mm`), grade `subgrid` por coluna (`max-content minmax(18mm, max-content) 6mm minmax(28mm, 1fr)`), número a `2,5 mm` da conta, `grid-auto-rows: 22 mm` (`20,5 mm` com caixa `Exemplo`), mantendo **`16 pt` integral em todas as 97 etapas** sem redução de fonte e sem estouro.
   - **Contas armadas (`stacked`) e divisão na chave (`long_division`, Fase 15):** **4 colunas × 5 linhas = 20 questões em 1 folha A4** (`column-gap: 4 mm`, `row-gap: 2 mm`), preservando `>= 32 mm` livres abaixo do traço (e `>= 28 mm` mesmo em multiplicação `2×2` com caixa `Exemplo`) e `>= 35 mm` de trabalho na divisão na chave.
   - **Neutralização de cabeçalho do navegador:** `document.title = "\u00A0"` (espaço inquebrável) + `history.replaceState(..., "", "/")` durante `window.print()`, restaurados em `afterprint`, acompanhado da dica recolhível na tela de prévia: `"A4, Retrato, Escala 100%, Margens Nenhuma, e desmarque 'Cabeçalhos e rodapés'."`.

3. **Alternativas avaliadas e descartadas:**
   - **A5 em pé + "2 páginas por folha" na impressora:** descartada pelo encolhimento duplo no WebView2/Edge ao selecionar A4 + 2-por-folha e pelo atrito de configuração manual a cada impressão.
   - **A4 paisagem com 2 meias-folhas lado a lado (layout inicial da Fase 14):** descartada por exigir troca manual para *Paisagem* na impressora e por reduzir a largura útil por coluna em enunciados largos (`MMC`/`MDC` e frações).
   - **Geração de PDF nativo em Rust (`printpdf`/headless):** descartada por violar a restrição de zero novas dependências e duplicar a renderização já unificada via CSS `@media print` + `window.print()` (ADR-0003).

## Consequências

- **1 folha de treino = 1 página A4 cheia** em todas as 97 etapas (em linha, armadas e divisão na chave), usando a configuração padrão de qualquer impressora doméstica.
- Fim da regra de "número par de páginas" e de referências a A5 / 2-por-folha no código, testes e documentação.
- Prévia na tela e impressão em papel renderizam o mesmo componente (`PrintableWorksheetDoc`) em escala fiel `210 × 297 mm`.
