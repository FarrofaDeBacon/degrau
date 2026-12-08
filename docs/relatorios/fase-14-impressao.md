# Relatório da Fase 14 — Correção de Impressão (Pivô A5 Retrato, Grade por Página, Cabeçalho Kumon, Lacunas e "Parou aqui")

- **Branch:** `fase-14-impressao` (sobre `main` `ad83f8d` / tag `v0.14.0-fase13`)
- **Versão:** `0.14.0` (mantida sem bump, sem tag e sem instaladores, conforme especificação)
- **Catálogo coberto:** 9 trilhas / **97 etapas** (incluindo `powers` da Fase 13) e **9 folhas de nivelamento**
- **Migrações novas:** nenhuma (`schema_version = 4` mantido; campo aditivo `target_seconds` opcional em `items_json`)
- **Dependências novas:** nenhuma (Rust ou JS); `capabilities/default.json` mantido em `["core:default"]`
- **Banco real (`%APPDATA%\com.degrau.desktop`):** intocado em todo o ciclo.

---

## 1. Resumo das Alterações (Pivô A5 Retrato + Fase 14 Consolidada)

1. **Página A5 em pé com páginas nomeadas e `margin: 0`** (`src/app.css`, `PrintableWorksheetDoc.svelte`, `AnswerKeyDoc.svelte`, `PrintableReportDoc.svelte`):
   - `@page sheet { size: 148mm 210mm; margin: 0; }` com padding interno de `10 mm` em `.print-page-sheet` (`148 × 209,5 mm`, área útil `128 × 190 mm`).
   - Removida toda a composição antiga de duas metades em A4 paisagem, o traço tracejado central e `planPrintSheets`. A junção de duas páginas por folha A4 paisagem fica delegada ao diálogo de impressão (`Páginas por folha: 2`).
   - `@page answerkey` e `@page report` (e a futura folha de lembretes) permanecem em A4 retrato (`margin: 0`, padding interno `15 mm`).
2. **Paginação sempre par e equilibrada (`planPrintPages`)** (`src/lib/print/plan-pages.ts`):
   - `paginas = ceil(N / 10)`; mínimo `2`; se ímpar, soma `1` — garantindo número sempre PAR de páginas por folha (`F-xxxx`) para que "2 páginas por folha" nunca misture duas folhas distintas na mesma face.
   - Exemplos verificados: `20 => [10, 10]`, `28 => [7, 7, 7, 7]`, `32 => [8, 8, 8, 8]`, `36 => [9, 9, 9, 9]`, `48 => [8×6]`, `64 => [8×8]`, `10 => [5, 5]`, `4 => [2, 2]`.
3. **Cabeçalho completo na página 1 e compacto nas páginas 2..N + Tempo-alvo + Caixa Exemplo** (`crates/core/src/domain/mod.rs`, `crates/core/src/services/worksheets.rs`, `PrintableWorksheetDoc.svelte`):
   - **Página 1 (`<= 30 mm`):** cabeçalho estilo Kumon completo (`Degrau`, Aluno, Data, Etapa — omitida em nivelamento —, `"Início __:__  Fim __:__  Tempo total __ min"`, código em caixa, `"página 1/N"`, `"Tempo-alvo: N min"` em treino, caixa `"Acertos ___ / N"` e, em nivelamento, `"Pode parar quando ficar muito difícil."`).
   - **Páginas 2..N (`<= 10 mm`):** cabeçalho compacto em uma linha `"Aluno • F-0001 • página p/N"` (sempre `"página p/N"`, nunca `"folha"`).
   - Tempo-alvo calculado no core (`compute_worksheet_target_seconds` / `target_minutes_from_seconds`) respeitando o Ritmo do aluno (`100/125/150/200%`) e meta apertada, persistido como campo aditivo `target_seconds` no topo de `items_json` (snapshots antigos reimprimem sem o campo).
   - Caixa `Exemplo` (`14 mm`, largura total logo abaixo do cabeçalho da página 1), reduzindo as linhas da página 1 de `15 mm` para `13 mm` (ou `14,5 mm` / `14 pt` em todas as páginas quando há Exemplo + fração com lacuna empilhada, preservando tipografia idêntica entre páginas).
4. **Grade compartilhada por página A5 sem estouro** (`src/app.css`, `PrintableWorksheetDoc.svelte`):
   - Uma coluna de linhas fixas (`15 mm` / `13 mm`) sobre `.print-questions-grid` com CSS `subgrid`: `max-content minmax(20mm, max-content) 7mm minmax(40mm, 1fr)`.
   - A largura da coluna da conta adapta-se ao maior enunciado da página (`min 20 mm`, `max 70 mm` para garantir linha de resposta `>= 40 mm` dentro dos `128 mm` úteis), alinhada à direita junto ao `"="`. O número fica colado à esquerda com largura `max-content`, alinhado à direita e folga exata de `3 mm` até a coluna da conta (`<= 4 mm` em todas as linhas).
   - Layout `blank` ocupa `grid-column: 2 / -1` alinhado à esquerda, sem `"="` e sem linha de resposta.
   - `overflow: hidden` como rede de segurança e `height: 100%` em `.print-question-prompt` para evitar corte de expoentes sobrescritos (`10²`, `2¹⁰`, `√(20² − 12²)`).
5. **Esforço máximo contra cabeçalho/rodapé do navegador + dica de impressão** (`src/routes/worksheets/+page.svelte`, `src/lib/i18n/locales/pt-BR.json`):
   - Antes de `window.print()`, troca `document.title` para `" "` e aplica `window.history.replaceState(..., "", "/")`, restaurando ambos em `afterprint` e `onDestroy`.
   - Ao lado do botão **Imprimir** na tela de prévia, há uma dica calma e recolhível (`"Como imprimir duas páginas por folha"`) com os parâmetros exatos do diálogo (`A4`, `Paisagem`, `Páginas por folha 2`, `Margens Nenhuma`, `Escala 100%`, desmarcar `'Cabeçalhos e rodapés'`).
6. **Caixas de lacuna e algarismos uniformes** (`src/lib/ui/FractionText.svelte`, `src/app.css`):
   - Todos os algarismos (inteiro, numerador, denominador) usam `font-size: 1em` na impressão e na tela; barra de fração de `0,3 mm` com folga de `1,5 mm`.
   - Toda lacuna `__` renderiza caixa com borda fina `>= 12 mm × 8 mm`, centralizada na barra quando em fração.
7. **Nivelamento longo ("Parou aqui") e deduplicação entre etapas** (`src/lib/ui/WorksheetGradeForm.svelte`, `crates/core/src/services/worksheets.rs`):
   - Botão `"Parou aqui"` em cada questão na correção de folhas de nivelamento (Digitar e Marcar), com resumo `"n questões não feitas"`, `"Desfazer"` e equivalência exata no core; folhas de treino permanecem inalteradas.
   - `create_placement_worksheet` evita repetir a mesma conta entre etapas com seeds determinísticas (validado nas 9 trilhas).
8. **Ajuste visual na Home** (`src/routes/+page.svelte`):
   - Botão `"Descobrir ponto de partida"` com `shrink-0 whitespace-nowrap` (uma única linha).

---

## 2. Glifo `√` (`DegrauMath`) e Expoentes Sobrescritos (`<sup>`) na Impressão

- **Geração reprodutível (`scripts/gen-degrau-math-font.mjs`):**
  - Script Node.js puro (zero dependências) que gera `static/fonts/degrau-math.ttf` (**844 bytes**, SHA-256 `0C1E1510948550DB2D940A7BDB51F0B5C4F12D1120174690C240000E02D94ECB`) contendo apenas `.notdef` (`gid 0`) e `U+221A SQUARE ROOT` (`gid 1`), carregada via `@font-face` (`font-family: "DegrauMath"; unicode-range: U+221A;`) sob CSP `font-src 'self'`.
- **Adequação visual (já aprovada pelo Diretor no PDF real da F-0001):**
  - Contorno vetorial fechado de 9 vértices (`unitsPerEm = 1000`, `advanceWidth = 660`, `sCapHeight = 720`, haste de `72–84` u/em, overshoot inferior `-36`, topo `+836`), escalando limpo em 300–600 dpi.
  - `.math-exp` (`font-size: 0.72em; line-height: 0; top: -0.44em;`) mantém o alinhamento de base em linhas de `15 mm` e `13 mm` sem corte vertical (validado no Playwright e no WebView2 real).

---

## 3. Verificação no Motor Real (`scripts/print-probe.mjs` — WebView2 / Windows)

- **Script:** `scripts/print-probe.mjs` (exclusivo para Windows e canal de teste; rejeitado em outros SOs).
- **Segurança de canal:** inicia `D:\degrau-teste\degrau-app.exe` com `DEGRAU_DATA_DIR` e `WEBVIEW2_USER_DATA_FOLDER` temporários e `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"` **somente por variável de ambiente** — `scripts/check-channel.js` (checagem #6) garante que `src-tauri/tauri.conf.json` e `src-tauri/src/` nunca contenham porta de depuração remota.
- **Motor real medido:** `Edg/158.0.4370.33` (WebView2 via `chromium.connectOverCDP` + `Page.printToPDF({ preferCSSPageSize: true })`).

| Trilha (nivelamento) | Páginas esperadas | Páginas PDF real | MediaBox PDF (pt) | `max \|Δx '='\|` | `max gap num→conta` | Header p1 (≤ 30 mm) | Header p2..N (≤ 10 mm) | Estouro / Issues |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `powers` (48 questões) | 6 | **6** | `420,00 × 594,96` | `0,00 px` | `3,00 mm` | `23,20 mm` | `6,22 mm` | `0` |
| `factors` (32 questões) | 4 | **4** | `420,00 × 594,96` | `0,00 px` | `3,00 mm` | `23,20 mm` | `6,22 mm` | `0` |
| `fractions` (64 questões) | 8 | **8** | `420,00 × 594,96` | `0,00 px` | `3,00 mm` | `23,20 mm` | `6,22 mm` | `0` |

- **Referência A5 retrato:** `419,53 × 595,28 pt` (tolerância `± 1,00 pt`; desvios reais de `0,47 pt` em largura e `0,32 pt` em altura).
- **Neutralização de título e URL no WebView2 real (medido em `powers`):**
  - Antes: `document.title = "Degrau"`, `location.href = "http://tauri.localhost/worksheets?printIds=..."` (`70.573` bytes com `displayHeaderFooter: true`).
  - Depois: `document.title = ""` (a partir de `" "`), `location.href = "http://tauri.localhost/"` (`70.639` bytes com `displayHeaderFooter: true`), removendo o título `"Degrau"` e o caminho/query `?printIds=...` caso o usuário deixe cabeçalhos do navegador marcados.

---

## 4. Binário de Teste Atualizado (`D:\degrau-teste\degrau-app.exe`)

- **Canal:** teste (`pnpm tauri build --no-bundle`, sem `DEGRAU_CHANNEL`, sem instaladores).
- **Arquivo:** `D:\degrau-teste\degrau-app.exe` (`19.254.272` bytes — idêntico byte a byte a `D:\degrau\target\release\degrau-app.exe`).
- **SHA-256:** `0EB820290412452904EFE29DB910AFB92C84285FECF99B0175C25A53F8BEE8E5`
- **Prova estática de `"Degrau (teste)"`:** no binário em `0x46CC5`, o compilador LLVM emite dois imediatos `movabs` contíguos (`48 B9 20 28 74 65 73 74 65 29 48 89 48 06 48 B9 44 65 67 72 61 75 20 28 48 89 08`), gravando `"Degrau ("` em `[rax]` e `" (teste)"` em `[rax+6]`, compondo exatamente `"Degrau (teste)"` (emitido exclusivamente quando `is_prod_channel == false`).

---

## 5. Quadro de Status Completo (Consolidada + Complemento + Pivô A5)

| Origem | Item / Requisito | Status | Implementação e Cobertura de Teste |
| :--- | :--- | :---: | :--- |
| Consolidada #1 / Pivô #4 | Alinhamento por grade compartilhada (`=` e linha de resposta idênticos em todas as linhas da página; distância número→conta ≤ 4 mm) | **Feito** | `src/app.css` (`.print-questions-grid` com `subgrid`, `max-content minmax(20mm, max-content) 7mm minmax(40mm, 1fr)`, `margin-right: 3mm` no número). Coberto por Playwright `e2e/print-layout.spec.ts` `(1)` (tolerância `0,5 px`, 10 etapas) e `(2)` (97 etapas + 9 nivelamentos) + WebView2 `scripts/print-probe.mjs` (`max \|Δx '='\| = 0 px`, `max gap = 3,00 mm`). |
| Consolidada #2 / Pivô #4 | Estouro à direita zero em todas as 97 etapas (incl. `powers`: `√(20^2 − 12^2)`, `10^6`) e nos 9 nivelamentos (`scrollWidth <= clientWidth`) | **Feito** | `src/app.css` (`max-width: 70mm`, `minmax(40mm, 1fr)`, `overflow: hidden`, `height: 100%` em `.print-question-prompt`). Coberto por Playwright `e2e/print-layout.spec.ts` `(2)` (1.940 questões de treino dos goldens v1–v6 + 9 folhas de nivelamento) + WebView2 `scripts/print-probe.mjs` (`issues: []`). |
| Consolidada #3 / Pivô #1 e #5 | Eliminação de cabeçalho/rodapé do navegador (`@page margin: 0`, neutralização de `document.title = " "` e `history.replaceState(..., "", "/")` + dica recolhível) | **Feito** *(validação nativa pendente pelo Diretor)* | `src/app.css` (`@page sheet/answerkey/report { margin: 0 }`), `src/routes/worksheets/+page.svelte` (`handlePrintNow`, `afterprint`, `onDestroy`, painel recolhível), `pt-BR.json`. Coberto por Playwright `e2e/print-layout.spec.ts` `(1)` e `(5)` + WebView2 `scripts/print-probe.mjs` (medição antes/depois de `title`/`url`). Validação visual no diálogo nativo marcada na Seção 6. |
| Consolidada #4 / Pivô #1 e #2 | Layout A4 paisagem em duas metades + traço central + `planPrintSheets` | **Substituído pelo pivô A5** | Removido (`src/lib/print/plan-sheets.ts` excluído) e substituído por páginas A5 retrato (`148 × 210 mm`) + `planPrintPages` (`src/lib/print/plan-pages.ts`, número sempre par ≥ 2: `20 => [10,10]`, `28 => [7×4]`, `32 => [8×4]`, `36 => [9×4]`, `48 => [8×6]`, `64 => [8×8]`, `10 => [5,5]`, `4 => [2,2]`). Coberto por Vitest `phase14-print.spec.ts` (`N = 1..130` + exemplos) + Playwright `(4)` + WebView2 `scripts/print-probe.mjs`. |
| Consolidada #5 / Pivô #3 e #4 | Tipografia idêntica entre páginas (`12 pt` número, `16 pt` enunciado — nunca `< 14 pt` —, `11 pt` cabeçalho) | **Feito** | `src/app.css` + `PrintableWorksheetDoc.svelte` (classe `print-page-fraction-blank-14pt` aplicada uniformemente a todas as páginas da folha quando há Exemplo + fração com lacuna). Coberto por Playwright `e2e/print-layout.spec.ts` `(3)` nas 9 trilhas. |
| Consolidada #6 | Caixas de lacuna (`__`) com borda fina `>= 12 × 8 mm`, centralizadas na barra com folga `>= 1,5 mm`, sem encostar em pontuação (folha, exemplo, tela e suporte a valor preenchido `blankValue`) | **Feito** | `src/lib/ui/FractionText.svelte` + `src/app.css` (`.math-blank-box`, `.math-blank-box-fraction`, `.math-blank-box-inline`, `margin-block: 1.5mm`). Gabarito mantém formato lista numerada compacta (`AnswerKeyItem` sem enunciado, conforme regra "conteúdo inalterado"), e `FractionText` já suporta `blankValue` preenchido dentro da caixa. Coberto por Vitest `phase14-print.spec.ts` + Playwright `e2e/print-layout.spec.ts` `(6)` (todas as 11 etapas `blank`, 220 questões: `factors.01/02`, `fractions.01/02/09`, `decimals.01/02`, `percent.02/04/11/15`). |
| Consolidada #7 | Algarismos do mesmo tamanho (`1em`) em inteiros, numeradores e denominadores (barra `0,3 mm`, folga `1,5 mm`), na folha e na tela | **Feito** | `src/app.css` (`.fraction-whole`, `.fraction-num`, `.fraction-den` em `1em`; `.fraction-bar` com `0,3 mm` e `1,5 mm` de folga). Coberto por Vitest `phase14-print.spec.ts` (CSS + `getComputedStyle`) e Playwright `e2e/print-layout.spec.ts` `(3)`. |
| Consolidada #8 | Botão **"Parou aqui"** na correção de nivelamento (Digitar e Marcar), resumo `"n questões não feitas"`, habilita `"Corrigir e salvar"`, treino inalterado, e prova de equivalência de `evaluate_fixed_placement` | **Feito** | `src/lib/ui/WorksheetGradeForm.svelte` + `pt-BR.json`. Coberto por Vitest `phase14-print.spec.ts` (Digitar, Marcar, Desfazer, treino bloqueado sem preencher todas) e Rust `crates/store-sqlite/tests/phase14_print_and_placement_tests.rs` (prova de equivalência entre restante em branco e restante marcado errado em `evaluate_fixed_placement` e `grade_placement_worksheet`). |
| Consolidada #9a | Evitar contas repetidas (mesmo operador e operandos) entre etapas no nivelamento com seeds determinísticas, mantendo snapshot na reimpressão | **Feito** | `crates/core/src/services/worksheets.rs` (`create_placement_worksheet` com `seen_prompts` determinístico). Coberto por Rust `phase14_print_and_placement_tests.rs` nas 9 trilhas. |
| Consolidada #9b | Botão **"Descobrir ponto de partida"** em uma única linha na Home | **Feito** | `src/routes/+page.svelte` (`shrink-0 whitespace-nowrap`). Coberto por Playwright `e2e/print-layout.spec.ts` `(1)` (`spanHeight <= 1,45 × lineHeight`). |
| Complemento A.1 / Pivô #3 | Cabeçalho estilo Kumon na página 1 (`<= 30 mm`: Degrau, Aluno, Data, etapa ou nivelamento + `"Pode parar quando ficar muito difícil."`, Início/Fim/Tempo total, código em caixa, `"página 1/N"`, `"Tempo-alvo: N min"`, caixa `"Acertos ___ / N"`) e compacto nas páginas 2..N (`<= 10 mm`: `"Aluno • F-0001 • página p/N"`) | **Feito** | `PrintableWorksheetDoc.svelte`, `src/app.css`, `pt-BR.json`. Coberto por Vitest `components.spec.ts` e `phase14-print.spec.ts`, Playwright `(2)`/`(3)`/`(4)` (altura `<= 30 mm` p1 e `<= 10 mm` p2..N, texto `"página"` sem `"folha"`) e WebView2 `scripts/print-probe.mjs` (`23,20 mm` e `6,22 mm`). |
| Complemento A.2 | **Tempo-alvo** calculado no core (`target_seconds` aditivo em `items_json`, ajustado pelo Ritmo `100/125/150/200%` e meta apertada; `target_minutes` opcional no DTO; compatibilidade com snapshots antigos) | **Feito** | `crates/core/src/domain/mod.rs`, `crates/core/src/services/worksheets.rs` (`compute_worksheet_target_seconds`, `target_minutes_from_seconds`), `src/lib/data/types.ts`, `contracts/get_worksheet_for_print.json`. Coberto por Rust `phase14_print_and_placement_tests.rs` (tabela `100/125/150/200%` × etapas de `12, 20, 35 s`, persistência e reimpressão de snapshot legado) + Vitest `components.spec.ts` e `contracts.spec.ts`. |
| Complemento A.3 / Pivô #3 | Caixa **"Exemplo"** na página 1 (`14 mm`, largura total logo abaixo do cabeçalho) com linhas de `13 mm` (e `>= 14 pt` com fração-lacuna), cabendo em 2 páginas A5 sem estouro | **Feito** | `PrintableWorksheetDoc.svelte` + `src/app.css` (`.print-example-box` `14 mm`, `.print-page-has-example` `--sheet-row-height: 13mm`). Coberto por Playwright `e2e/print-layout.spec.ts` `(4)` (`addition.05`, `fractions.05`, `decimals.01`, `percent.02`, `powers.05`, `powers.12` — todos exatamente 2 páginas A5) e `(2)` (97 etapas). |
| Fase 13→14 | Documentação do glifo `√` (`DegrauMath`, `scripts/gen-degrau-math-font.mjs`) e comportamento de `<sup>` nas linhas de `15 mm` e `13 mm` | **Feito** | Seção 2 deste relatório + `scripts/gen-degrau-math-font.mjs` (idêntico byte a byte a `static/fonts/degrau-math.ttf`, 844 bytes). Validado em Playwright `smoke.spec.ts` (Fase 13), `print-layout.spec.ts` `(1)`/`(2)`/`(4)` e WebView2 `scripts/print-probe.mjs` (`powers`). |
| Pivô #8 | Sonda no motor real WebView2 (`scripts/print-probe.mjs`, Windows + canal teste, `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` só por env) + guarda em `check-channel.js` | **Feito** | `scripts/print-probe.mjs`, `scripts/check-channel.js` (#6). Executado no `Edg/158.0.4370.33` (Seção 3: `powers` 6p, `factors` 4p, `fractions` 8p, A5 `420 × 594,96 pt`, 0 estouros) e `node scripts/check-channel.js` em `pnpm verify`. |
| Pivô #1 / #9 | Documentação (`docs/04-design-system.md` §4/§4.1, `AGENTS.md` regra 17, `docs/relatorios/README.md`) + binário de teste em `D:\degrau-teste\degrau-app.exe` (SHA-256 + prova estática) | **Feito** | Atualizados nesta branch; binário verificado na Seção 4 (`0EB820...`, `0x46CC5`). |
| Complemento B / Pivô #6 | **Fase 15 — Contas armadas e chave de divisão** (grades A5: `stacked` 2×5, `long_division` 2×5, `horizontal` 1×10; nivelamento sempre horizontal) | **Próxima etapa (PR próprio)** | Branch `fase-15-contas-armadas` criada a partir de `fase-14-impressao` (PR com base `fase-14-impressao`). |
| Consolidada (melhoria separada) | **Folha de lembretes** (A4 retrato, P&B, até 8 etapas/página, botão "Imprimir lembretes") | **Próxima etapa (PR próprio)** | PR próprio após a Fase 15, conforme orientação do Diretor. |

---

## 6. Nota Obrigatória de Validação Manual no Diálogo Nativo

> **Validação pendente pelo Diretor no executável de teste (`D:\degrau-teste\degrau-app.exe`, via `Degrau-Teste.bat`):** a ausência de cabeçalho e rodapé do navegador e o funcionamento da opção **"Páginas por folha: 2"** (em A4 Paisagem, Margens Nenhuma, Escala 100%, "Cabeçalhos e rodapés" desmarcado) no diálogo nativo de impressão do WebView2 serão validados manualmente pelo Diretor.
