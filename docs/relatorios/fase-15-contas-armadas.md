# Relatório da Fase 15 — Contas Armadas e Chave de Divisão (A4 Retrato 4×5 — 1 Folha = 20 Questões)

- **Branch:** `fase-15-contas-armadas` (criada a partir de `fase-14-impressao` `857cc20`; PR com base `fase-14-impressao`, pronto para rebase sobre `main` após o merge do PR #17)
- **Versão:** `0.14.0` (mantida sem bump, sem tag e sem instaladores)
- **Escopo estrito:** impressão de folhas de treino (`kind = practice`) e folhas de nivelamento (`kind = placement`, com seções mistas por etapa mantendo o mesmo número de páginas A4). Tela do bloco, correção, gabarito (lista numerada), motor de geração, goldens e snapshots permanecem inalterados.
- **Migrações / Dependências / Capabilities:** nenhuma migração nova (`schema_version = 4`), nenhuma dependência nova (Rust ou JS), `capabilities/default.json = ["core:default"]`.
- **Banco real (`%APPDATA%\com.degrau.desktop`):** intocado em todo o ciclo.

---

## 1. Resumo das Alterações

1. **Estilo de impressão por etapa no catálogo do core (`PrintStyle` e `list_track_catalog`)** (`crates/core/src/levels/mod.rs`, `src/lib/data/types.ts`, `src/lib/data/fixtures/contracts/list_track_catalog.json`):
   - Enum `PrintStyle`: `"horizontal" | "stacked" | "long_division"`.
   - `TrackInfo` expõe `stages: [{ stage_id, print_style }]` para todas as **97 etapas** oficiais do catálogo (9 trilhas):
     - `addition`: `01..04` horizontal, **`05..09` stacked** (5 etapas).
     - `subtraction`: `01..04` horizontal, **`05..09` stacked** (5 etapas).
     - `multiplication`: `01..05` horizontal, **`06..07` stacked** (2 etapas).
     - `division`: `01` horizontal, **`02..05` long_division** (4 etapas; `03` e `05` com caixa `"resto"`).
     - `decimals`: `01..04` horizontal, **`05..09` stacked com vírgulas alinhadas** (5 etapas), `10..11` horizontal, **`12..13` stacked alinhado pela direita** (2 etapas), `14..16` horizontal.
     - `factors`, `fractions`, `percent`, `powers`: todas `horizontal` (51 etapas).
     - Total: **19** `stacked` + **4** `long_division` = **23 etapas** armadas/chave e **74** `horizontal`.
2. **Função pura `print_parts(stage_id, prompt)` e DTO `get_worksheet_for_print`** (`crates/core/src/print.rs`, `crates/core/src/domain/mod.rs`, `crates/core/src/services/worksheets.rs`):
   - `print_parts` deriva `Option<PrintParts { operator, operands }>` diretamente do `prompt` gravado no snapshot (sem alterar `items_json`, funcionando inclusive para folhas antigas já gravadas).
   - Regras de ordenação: em subtração (`−`), o minuendo fica sempre em cima; em adição (`+`) e multiplicação (`×`), o operando com mais algarismos ASCII fica em cima (empate: mantém ordem do prompt); em divisão (`÷`), `operands = [dividendo, divisor]`; etapas horizontais retornam `None`.
   - `PrintableWorksheet` expõe `print_style` e `PrintableQuestion` expõe `parts` opcional (populado para etapas `stacked`/`long_division` tanto em `practice` quanto em `placement`, **nunca** expondo `stage_id`, resposta, `expected_display` ou `error_tags`).
   - **Nivelamento com contas armadas e chave de divisão (`planMixedPrintPages`):** agrupa questões consecutivas por estilo (`horizontal`, `stacked`, `long_division`) em seções A4 retrato preservando o número de folhas de cada trilha (`addition` 2p: 16 em linha + 20 armadas; `subtraction` 2p: 16 + 20; `multiplication` 2p: 20 + 8; `division` 1p: 4 em linha + 16 na chave; `decimals` 4p: 16 + 20 + 8+8 + 12).
3. **Componentes de célula e grades A4 retrato `4 colunas × 5 linhas` (1 folha = 20 questões)** (`src/lib/ui/StackedQuestionCell.svelte`, `src/lib/ui/LongDivisionQuestionCell.svelte`, `src/lib/ui/PrintableWorksheetDoc.svelte`, `src/app.css`):
   - **`stacked` (`questions_per_page = 20`, 4×5 em 1 única folha A4):** número pequeno (`10,5 pt`) no canto superior esquerdo; algarismos em `16 pt tabular-nums` alinhados à direita; operador à esquerda do segundo operando; risco horizontal de `0,4 mm`; espaço livre abaixo do risco **`>= 32 mm`** (`>= 28 mm` garantido inclusive em `multiplication.07` e em `decimals.13` com caixa `Exemplo` de `14 mm` na mesma folha A4!).
   - **Decimais `05..09` (vírgulas alinhadas):** grade de 4 colunas compartilhadas (`[operador] [parte inteira à direita] [vírgula] [parte decimal à esquerda]`); operandos inteiros (ex.: `3 − 0,4` em `decimals.08`) exibem somente a parte inteira alinhada às unidades, sem acrescentar zeros. Em `decimals.12..13`, o alinhamento é pela direita (sem alinhar vírgulas).
   - **`long_division` (`questions_per_page = 20`, 4×5 em 1 única folha A4):** chave no padrão brasileiro com dividendo à esquerda (`16 pt`), barra vertical e traço sob o divisor (`0,45 mm`), área do quociente `>= 14 × 8 mm`, espaço livre **`>= 35 mm`** (`>> 22 mm`) abaixo do dividendo e caixinha `"resto"` (`9 pt`, `>= 10 × 7 mm`) abaixo da chave nas etapas `division.03` e `division.05`.
   - **CI em PRs empilhados (`.github/workflows/ci.yml`):** removido o filtro `branches: [main]` de `pull_request` (mantendo `push` exclusivo para `main`) para que PRs com base em outra branch de fase executem os 3 jobs do CI sem duplicar execuções em `push`.
4. **Documentação atualizada:** `docs/04-design-system.md` (§4.2 "Estilos de impressão") e `docs/03-regras-negocio.md` (§14.3, decisão de nivelamento sempre `horizontal`).

---

## 2. Matriz Item -> Implementação -> Teste

| Item da Especificação (Complemento B + Pivô A5 #6) | Implementação | Cobertura de Teste |
| :--- | :--- | :--- |
| 1. `print_style` e `questions_per_page` por etapa no catálogo (`list_track_catalog`) para todas as 97 etapas (`6` em `multiplication.07` e `decimals.13`; `10` nas demais) | `crates/core/src/levels/mod.rs` (`PrintStyle`, `stage_print_style`, `stage_questions_per_page`, `TrackInfo.stages`), `src/lib/data/mock-backend.ts`, `list_track_catalog.json` | Rust `crates/core/tests/phase15_print_parts_tests.rs` (97 etapas: 19 `stacked`, 4 `long_division`, 74 `horizontal`; `questions_per_page` 6 vs 10) + Vitest `contracts.spec.ts` e `phase15-print-styles.spec.ts` |
| 2. Função pura `print_parts(stage_id, prompt)` + DTO `get_worksheet_for_print` sem respostas/tags e compatível com snapshot legado | `crates/core/src/print.rs`, `crates/core/src/services/worksheets.rs`, `crates/core/src/domain/mod.rs`, `get_worksheet_for_print.json` | Rust `phase15_print_parts_tests.rs` (**23 etapas × 1.000 seeds × 20 questões = 460.000 itens** com round-trip, minuendo em cima, mais algarismos em cima, dividendo/divisor exatos e `None` nas 74 horizontais) + `crates/store-sqlite/tests/phase15_print_dto_tests.rs` (varredura JSON sem resposta/tags, snapshot legado e nivelamento horizontal) |
| 3. Componentes `StackedQuestionCell`, `LongDivisionQuestionCell` e seleção de grade por estilo | `StackedQuestionCell.svelte`, `LongDivisionQuestionCell.svelte`, `PrintableWorksheetDoc.svelte`, `src/app.css` | Vitest `src/lib/print/phase15-print-styles.spec.ts` (5 testes: algarismos à direita, operador, risco, espaço de resposta, vírgulas alinhadas, operando inteiro sem zeros, chave com/sem `"resto"`, grade por estilo e nivelamento horizontal) + `components.spec.ts` |
| 4. (a)-(g) Playwright E2E em modo `print` (alinhamento `<= 0,5 px`, vírgulas alinhadas, alturas mínimas `>= 9 mm` / `>= 28 mm` em 2×2 / `>= 22 mm` em chave, grades `2×5` / `2×3` / `1×10`, zero estouro nas 23 etapas, PDFs A5 de 2 e 4 páginas e nivelamento horizontal) | `e2e/phase15-print-styles.spec.ts` + `e2e/print-layout.spec.ts` | Playwright `pnpm test:e2e`: **13/13 verde** (42 páginas `stacked` incl. 4p `2×3` com `>= 28 mm` em `multiplication.07` e `decimals.13` + 8 páginas `long_division` com `>= 22 mm` e `"resto"` + 12 PDFs A5 + 97 etapas + 9 nivelamentos + 10 smoke E2E, zero requisições externas e zero erros) |
| 5. Documentação | `docs/04-design-system.md` §4.2, `docs/03-regras-negocio.md` §14.3, `docs/relatorios/README.md` | Revisão + `pnpm verify` (14/14) |
| 6. Sonda no WebView2 real + binário de teste | `scripts/print-probe.mjs` sobre `D:\degrau-teste\degrau-app.exe` | WebView2 `Edg/158.0.4370.33`: **3/3 verde** (`powers` 6p, `factors` 4p, `fractions` 8p, A5 `420 × 594,96 pt`, 0 estouros) |

---

## 3. Binário de Teste Atualizado (`D:\degrau-teste\degrau-app.exe`)

- **Canal:** teste (`pnpm tauri build --no-bundle`, sem `DEGRAU_CHANNEL`, sem instaladores).
- **Arquivo:** `D:\degrau-teste\degrau-app.exe` (`19.275.776` bytes — idêntico byte a byte a `D:\degrau\target\release\degrau-app.exe`).
- **SHA-256:** `8DF911A7395AB645365F4C50F7FA5CEBE13DA09470F971659C7F5A5BA82B9959`
- **Prova estática de `"Degrau (teste)"`:** em `0x46C85`, `48 B9 20 28 74 65 73 74 65 29 48 89 48 06 48 B9 44 65 67 72 61 75 20 28 48 89 08` (`movabs rcx, " (teste)"` + `movabs rcx, "Degrau ("`, compondo `"Degrau (teste)"`, emitido exclusivamente quando `is_prod_channel == false`).
