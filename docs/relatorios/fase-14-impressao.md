# Relatório da Fase 14 — Correção de Impressão (A4 Paisagem, Cabeçalho Estilo Kumon, Lacunas e "Parou aqui")

- **Branch:** `fase-14-impressao` (rebased sobre `main` `ad83f8d` / tag `v0.14.0-fase13`)
- **Versão:** `0.14.0` (mantida sem bump, sem tag e sem instaladores, conforme especificação)
- **Catálogo coberto:** 9 trilhas / **97 etapas** (incluindo `powers` da Fase 13) e **9 folhas de nivelamento**
- **Migrações novas:** nenhuma (`schema_version = 4` mantido; campo aditivo `target_seconds` opcional em `items_json`)
- **Dependências novas:** nenhuma (Rust ou JS); `capabilities/default.json` mantido em `["core:default"]`
- **Banco real (`%APPDATA%\com.degrau.desktop`):** intocado em todo o ciclo.

---

## 1. Resumo das Alterações

1. **A4 paisagem com páginas nomeadas e `margin: 0`** (`src/app.css`, `PrintableWorksheetDoc.svelte`, `AnswerKeyDoc.svelte`, `PrintableReportDoc.svelte`):
   - `@page sheet { size: A4 landscape; margin: 0; }` com padding interno de `12 mm` em `.print-page-sheet` (`297 × 209,5 mm`), exibido na proporção real também na prévia da tela.
   - `@page answerkey` e `@page report` em A4 retrato com `margin: 0` e padding interno de `15 mm`.
   - Duas metades lado a lado separadas por traço tracejado vertical central (`0,4 mm`), cada uma com grade de altura fixa (`15 mm` padrão; `13 mm` com caixa de Exemplo; `14,8 mm` / `14 pt` quando há Exemplo + fração com lacuna empilhada; `16,5 mm` / `16 pt` em nivelamento com fração com lacuna empilhada).
2. **Alinhamento por grade fixa sem estouro**:
   - Equações em grade `9mm 56mm 7mm minmax(40mm, 1fr)` (`column-gap: 2mm`), com `=` na 3ª coluna e linha de resposta preenchendo a 4ª coluna (`>= 40 mm`), `overflow: hidden` como rede de segurança e `tabular-nums`.
   - Layout `blank` em grade `9mm minmax(0, 1fr)` alinhado à esquerda, sem `=` e sem linha de resposta.
   - Prompts com expoente e raiz de `powers` (incluindo `√(20^2 − 12^2)` e `10^6`) cabem na coluna da conta sem estouro e com `height: 100%` em `.print-question-prompt` para que o sobrescrito nunca seja cortado.
3. **Cabeçalho estilo Kumon completo em toda folha física + Tempo-alvo + Caixa Exemplo** (`crates/core/src/domain/mod.rs`, `crates/core/src/services/worksheets.rs`, `PrintableWorksheetDoc.svelte`):
   - Removido o cabeçalho compacto inconsistente da página 2: toda folha física traz o cabeçalho completo (`Degrau`, Aluno, Data, Etapa ou Nivelamento + `"Pode parar quando ficar muito difícil."`, `"Início __:__  Fim __:__  Tempo total __ min"`, código em caixa, `"folha x/y"` quando multi-folha, `"Tempo-alvo: N min"` em treino e caixa `"Acertos ___ / N"`).
   - Tempo-alvo calculado no core na criação da folha (`compute_worksheet_target_seconds` / `target_minutes_from_seconds`) respeitando o Ritmo do aluno (`100/125/150/200%`) e meta apertada, gravado como campo aditivo `target_seconds` no topo de `items_json` (snapshots antigos continuam reimprimindo normalmente sem o campo).
   - Caixa `Exemplo` em largura total (`14 mm` de altura) logo abaixo do cabeçalho.
4. **Paginação equilibrada (`planPrintSheets`)** (`src/lib/print/plan-sheets.ts`):
   - `20 => 10/10`; `36 => 9/9 + 9/9`; `28 => 7/7 + 7/7`; `32 => 8/8 + 8/8`; `48 => 3 × 8/8`; `64 => 4 × 8/8`; `4 => 2/2`.
5. **Caixas de lacuna e algarismos uniformes** (`src/lib/ui/FractionText.svelte`, `src/app.css`):
   - Removido `font-size: 0.78em` de `.fraction-num` / `.fraction-den`: todos os algarismos (inteiro, numerador, denominador) usam `font-size: 1em` tanto na impressão quanto na tela; barra de fração de `0,3 mm` com folga de `1,5 mm`.
   - Toda lacuna `__` (numerador, denominador, sequência, misto, exemplo, tela e gabarito com valor preenchido) renderiza caixa com borda fina `>= 12 mm × 8 mm`, centralizada na barra quando em fração e com margem lateral para não encostar em pontuação.
6. **Nivelamento longo ("Parou aqui") e deduplicação entre etapas** (`src/lib/ui/WorksheetGradeForm.svelte`, `crates/core/src/services/worksheets.rs`):
   - Botão `"Parou aqui"` em cada questão na correção de folhas de nivelamento (modos Digitar e Marcar): marca todas as seguintes como `"Não feita"` (enviadas como `""` ou `false`), exibe o resumo `"n questões não feitas"` com opção `"Desfazer"` e habilita `"Corrigir e salvar"`. Folhas de treino permanecem inalteradas.
   - `create_placement_worksheet` evita repetir a mesma conta entre etapas com derivação determinística de seeds (validado nas 9 trilhas), preservando o snapshot como fonte da reimpressão.
7. **Ajuste visual na Home** (`src/routes/+page.svelte`):
   - Botão `"Descobrir ponto de partida"` configurado com `shrink-0 whitespace-nowrap` para nunca quebrar em duas linhas.

---

## 2. Glifo `√` (`DegrauMath`) e Expoentes Sobrescritos (`<sup>`) na Impressão

- **Geração reprodutível (`scripts/gen-degrau-math-font.mjs`):**
  - Script Node.js puro (zero dependências externas) que monta uma fonte TrueType SFNT completa de **844 bytes** em `static/fonts/degrau-math.ttf` contendo apenas `.notdef` (`gid 0`) e `U+221A SQUARE ROOT` (`gid 1`), carregada via `@font-face` (`font-family: "DegrauMath"; unicode-range: U+221A;`) e compatível com CSP `font-src 'self'`.
- **Adequação do desenho do glifo `√` à impressão P&B:**
  - **Proporção:** `unitsPerEm = 1000`, `advanceWidth = 660`, `leftSideBearing = 42`, `rightSideBearing = 12`, `sCapHeight = 720`, `ascender = 880`, `descender = -200` — métricas alinhadas às fontes sans-serif do sistema (`Segoe UI` / `Liberation Sans`) para manter ritmo horizontal uniforme com os algarismos em `16 pt`.
  - **Espessura do traço:** contorno vetorial fechado de 9 vértices (sem bitmap, escala limpa em 300–600 dpi) com haste de `72–84` unidades por 1000 (`~7,5–8,4%` do em), equivalente ao peso Regular/Medium dos algarismos em `16 pt` na impressão em preto e branco.
  - **Alinhamento com a linha de base e com o radicando:** vértice inferior em `y = -36` (leve overshoot óptico abaixo da baseline `0`, padrão tipográfico para pontas agudas apoiarem visualmente na linha de base) e topo da haste em `y = 836` (`116` unidades acima de `sCapHeight = 720`), ficando visivelmente mais alto que os algarismos do radicando sem invadir a linha de cima. Quanto à barra superior (vínculo): seguindo o ADR-0014, o aplicativo utiliza o sinal prefixo Unicode `U+221A` sem overbar dinâmico, agrupando radicandos compostos com parênteses explícitos (ex.: `√(20² − 12²)`) para leitura inequívoca na tela e no papel.
- **Comportamento do expoente sobrescrito (`<sup class="math-exp">`) nas linhas de `15 mm` e `13 mm`:**
  - `.math-exp` utiliza `font-size: 0.72em; line-height: 0; vertical-align: baseline; position: relative; top: -0.44em;`.
  - O `line-height: 0` garante que a presença do expoente não altere a altura da linha nem desalinhe a base da expressão em relação ao `=` e à linha de resposta.
  - Em `16 pt` (`5,64 mm`), a altura visual total de base + expoente (`~11,5 pt` deslocado `-0,44em`) fica em torno de `~7,5 mm`; com `.print-question-prompt { height: 100%; }`, o sobrescrito dispõe de folga vertical confortável tanto nas linhas de `15 mm` (folha de nivelamento de `powers`, 48 questões em 3 folhas 8/8) quanto nas linhas de `13 mm` (folhas de treino de `powers.01..12` com caixa `Exemplo` de `14 mm`), sem corte e sem estouro horizontal ou vertical.

---

## 3. Matriz Item -> Implementação -> Teste

| Item da Especificação | Implementação | Cobertura de Teste |
| :--- | :--- | :--- |
| 1. Desalinhamento de `=` e linha de resposta | Grade fixa `9mm 56mm 7mm minmax(40mm, 1fr)` em `src/app.css` e `PrintableWorksheetDoc.svelte` | Playwright `e2e/print-layout.spec.ts` `(1)` — `getBoundingClientRect` (`<= 0,5 px`) em soma 01/09, subtração 09, multiplicação 07, frações 16, decimais 13, porcentagem 12, factors 06 e powers 05/12 |
| 2. Estouro à direita (crítico) | A4 paisagem `297 mm`, 2 metades de `136,5 mm`, `minmax(40mm, 1fr)`, `overflow: hidden` e `height: 100%` | Playwright `e2e/print-layout.spec.ts` `(2)` — todas as **97 etapas** (9 trilhas, 1.940 questões reais dos goldens v1–v6, incl. `√(20^2 − 12^2)` e `10^6`) + **9 folhas de nivelamento** (incl. 64 de frações e 48 de powers), zero estouro (`0,5 px`) e `scrollWidth <= clientWidth` |
| 3. Cabeçalho/rodapé do navegador (WebView2) | `@page` com `margin: 0` (`sheet`, `answerkey`, `report`) + padding interno (`12 mm` / `15 mm`) | Playwright `e2e/print-layout.spec.ts` `(4)` e `(5)` — `CSSPageRule` com `margin: 0` e MediaBox A4 paisagem/retrato (±1 pt) |
| 4. Páginas desequilibradas (36, 28, 32, 48, 64) | `planPrintSheets` em `src/lib/print/plan-sheets.ts` | Vitest `phase14-print.spec.ts` (`N = 1..100` + exemplos obrigatórios) e Playwright `(4)` (PDF 2p para 36, 2p para 32, 3p para 48, 4p para 64) |
| 5. Tipografia inconsistente entre páginas/metades | Cabeçalho completo em toda folha + CSS único por documento | Playwright `e2e/print-layout.spec.ts` `(3)` — `fontSize` e `fontWeight` idênticos entre páginas e metades |
| 6. Caixas de lacuna (`__`) em numerador, denominador, sequência, misto, exemplo, tela e gabarito | `FractionText.svelte` + `.math-blank-box` (`>= 12 mm × 8 mm`, barra `0,3 mm`, folga `1,5 mm`) | Vitest `phase14-print.spec.ts` + Playwright `(6)` em todas as 11 etapas `blank` (`220` questões) |
| 7. Algarismos do mesmo tamanho entre inteiro e fração | `font-size: 1em` em `.fraction-whole`, `.fraction-num`, `.fraction-den` | Vitest `phase14-print.spec.ts` (CSS + `getComputedStyle` em jsdom) + Playwright `(3)` |
| 8. Correção de nivelamento longo ("Parou aqui") | `WorksheetGradeForm.svelte` (modos Digitar e Marcar; treino inalterado) | Vitest `phase14-print.spec.ts` + Rust `phase14_print_and_placement_tests.rs` (equivalência `evaluate_fixed_placement` e `grade_placement_worksheet`) |
| 9a. Evitar conta repetida entre etapas no nivelamento | Deduplicação determinística por `seen_prompts` em `create_placement_worksheet` | Rust `phase14_print_and_placement_tests.rs` (9 trilhas) |
| 9b. Botão "Descobrir ponto de partida" em 1 linha | `shrink-0 whitespace-nowrap` em `src/routes/+page.svelte` | Playwright `e2e/print-layout.spec.ts` `(1)` — altura do texto `<= 1,45 × lineHeight` |
| A.1 Cabeçalho estilo Kumon (código, `folha x/y`, `Tempo-alvo`, `Acertos ___ / N`) | `PrintableWorksheetDoc.svelte` + `pt-BR.json` | Vitest `components.spec.ts` e `phase14-print.spec.ts` + Playwright `(3)` e `(4)` |
| A.2 Tempo-alvo no core (`target_seconds` / `target_minutes`) + compatibilidade com snapshot antigo | `crates/core/src/services/worksheets.rs` + `domain/mod.rs` + `contracts.rs` | Rust `phase14_print_and_placement_tests.rs` (tabela `100/125/150/200%` × `12/20/35s`, persistência e snapshot legado) + Vitest |
| A.3 Caixa Exemplo (`14 mm`, linhas `13 mm` / `14,8 mm`, fonte `>= 14 pt`) | `PrintableWorksheetDoc.svelte` + `src/app.css` | Playwright `(4)` — 1 página A4 paisagem com e sem Exemplo para `addition.05`, `fractions.05`, `decimals.01`, `percent.02`, `powers.05` e `powers.12` |
| Glifo `√` (`DegrauMath`) e `<sup>` na impressão | `scripts/gen-degrau-math-font.mjs`, `static/fonts/degrau-math.ttf`, `src/app.css` | Seção 2 acima + Playwright `smoke.spec.ts` (Fase 13) + `print-layout.spec.ts` `(1)`, `(2)`, `(4)` |
| Documentação | `docs/04-design-system.md` §4.1, `AGENTS.md` regra 17, `docs/relatorios/README.md` | Revisão manual + `pnpm verify` |

---

## 4. Nota Obrigatória de Validação Manual no WebView2

> **Validação pendente no executável de teste:** a ausência de cabeçalho e rodapé do navegador no diálogo nativo de impressão do WebView2, bem como a avaliação visual do glifo `√` (`DegrauMath`) e do alinhamento dos expoentes sobrescritos nas folhas de **Potências e raízes**, será validada pelo Diretor no executável de teste (`D:\degrau-teste\degrau-app.exe`, via `Degrau-Teste.bat`), pois o `page.pdf` do Playwright não reproduz cabeçalhos e rodapés do diálogo nativo do navegador.
