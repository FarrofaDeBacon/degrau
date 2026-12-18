# Relatório PR A — Exportação de Folhas em PDF, Tempo na Correção e Campos `[quociente] r [resto]`

**Branch:** `feat/pdf-folhas`
**Base:** `main` (`5c41929` / `v0.15.0`)
**Versão:** `0.15.0` (sem incremento de versão, sem tag, sem instaladores — pré-release `0.16.0`)
**Status:** Concluída, verificada e pronta para revisão via Pull Request

---

## 1. Resumo Executivo

Este PR (PR A da frente pré-release `0.16.0`) entrega três frentes sem migração SQL (`schema_version = 4` congelado), sem novos crates no `Cargo.lock` e mantendo `capabilities/default.json` em `["core:default"]` com isolamento 100% offline:

1. **Exportação direta de folhas e gabaritos em PDF (Windows / WebView2 `PrintToPdf`):**
   - Salva **um arquivo PDF por folha** e o **gabarito sempre em arquivo PDF separado**, sem diálogo de impressão e sem cabeçalho/rodapé do navegador (`ShouldPrintHeaderAndFooter = false`, A4 retrato, margens `0`, escala `100%`).
   - Nomenclatura pura no core (`pdf_file_name`), ASCII, sem espaços, sem acentos e sem nome do aluno (`Soma_Nivel05_F-0012.pdf`, `Nivelamento_Fracoes_F-0094.pdf`, sufixo `_Gabarito` no gabarito). Sobrescreve arquivo existente de mesmo nome.
   - Pasta de destino escolhida por diálogo nativo do Rust (`tauri-plugin-dialog`) e persistida em `setting["pdf_export_dir"]`; nova seção **PDFs** em **Configurações** com pasta atual, **Alterar pasta** e **Copiar caminho** (sem abrir Explorer / sem plugin novo).
   - Botões **Salvar PDF** na prévia de impressão, **Salvar PDF** e **PDF do gabarito** em cada linha de **Ver folhas**, com feedback calmo e **Copiar caminho**.
   - Em sistemas fora do Windows (`cfg(not(windows))`), `export_worksheet_pdfs` devolve erro tipado `[pdf:pdf_export_unsupported]`.
2. **Tempo na correção de folhas:**
   - Em **folha de treino**, o card **Tempo total** (minutos e segundos) foi movido para o **topo** do formulário `WorksheetGradeForm`, mantendo obrigatoriedade para salvar.
   - Em **folha de nivelamento**, foi adicionado **Tempo total (opcional)** no topo do formulário, persistido como `total_seconds` opcional em `setting["placement_grading:<id>"]`, exibido na tela e na impressão do resultado do nivelamento, sem participar de nenhuma regra de avaliação e preservado em backup/restauração.
3. **Complemento — Campos separados `[quociente] r [resto]` na correção (modo Digitar):**
   - Em `WorksheetGradeForm` (modo **Digitar**, treino e nivelamento), questões com `answer_kind === "quotient_remainder"` exibem dois campos numéricos lado a lado (`aria-label="Quociente"` e `aria-label="Resto"`, `min-w` para 5 dígitos) separados pelo marcador fixo `r`.
   - Submete exatamente a mesma string `"q r resto"` ao core (sem mudar motor nem contrato IPC).
   - Atalhos de teclado: `r`, `R` ou espaço no quociente move o foco para o resto sem inserir o caractere; `Enter` avança `quociente -> resto -> próxima questão`; colar `"5 r 2"`, `"5r2"` ou `"5 R 2"` preenche os dois campos automaticamente. Demais `answer_kind`, modo **Marcar**, `/block` e `/placement` permanecem intactos.

---

## 2. Decisões e ADRs

- **[ADR-0018](../decisions/0018-exportacao-pdf-webview2.md)** (criado antes do código): especifica a exportação de PDF via `ICoreWebView2_7::PrintToPdf` em janela auxiliar oculta (`pdf-export-<uuid>`), reutilizando `webview2-com = "=0.39.1"` e `windows-core = "=0.62.2"` já presentes no `Cargo.lock` (**0 novos `[[package]]`** no lockfile).
  - *Achados reais validados na sonda WebView2:*
    1. A janela auxiliar deve reutilizar exatamente o `additionalBrowserArgs` da janela principal (`tauri.conf.json`) para compartilhar o mesmo `user_data_folder` sem `HRESULT 0x8007139F` (`ERROR_INVALID_STATE`) e manter o bloqueio offline (`--host-resolver-rules`).
    2. `src-tauri/capabilities/default.json` autoriza `"windows": ["main", "pdf-export-*"]`, preservando `"permissions": ["core:default"]`.
    3. Em `/worksheets/pdf-render`, `waitForFontsAndPaint` usa fallback curto quando `document.hidden === true` para não bloquear indefinidamente em `requestAnimationFrame` pausado em janelas ocultas.
- **[ADR-0017](../decisions/0017-resultado-nivelamento-em-setting.md)** (atualizado): adiciona `total_seconds?: u32` (opcional) ao JSON `placement_grading:<worksheet_id>`, mantendo retrocompatibilidade com registros antigos sem o campo.

---

## 3. Alterações Principais

### Core & Store Rust
- `crates/core/src/domain/mod.rs` e `crates/core/src/lib.rs`: tipos `PdfExportKind`, `ExportedPdfFile`, `PdfExportResult`; campo opcional `total_seconds` em `StoredPlacementGrading` e `PlacementResultDetail`.
- `crates/core/src/services/worksheets.rs`: função pura `pdf_file_name`, constante `SETTING_PDF_EXPORT_DIR`, serviços `get_pdf_export_folder`, `set_pdf_export_folder`, `plan_pdf_export`, `grade_placement_worksheet_with_time` e leitura de `total_seconds` em `get_placement_result`.
- `crates/store-sqlite/tests/pdf_export_and_placement_time_tests.rs`: 3 suítes de testes (212 combinações de `pdf_file_name`, `total_seconds` + JSON legado e backup/restauração).

### Desktop Tauri
- `src-tauri/Cargo.toml` e `Cargo.lock`: `[target.'cfg(windows)'.dependencies]` com `webview2-com = "=0.39.1"` e `windows-core = "=0.62.2"` (zero pacotes novos no lockfile).
- `src-tauri/capabilities/default.json`: `"windows": ["main", "pdf-export-*"]`, `"permissions": ["core:default"]`.
- `src-tauri/src/commands/pdf.rs`: comandos `get_pdf_export_folder`, `choose_pdf_export_folder`, `export_worksheet_pdfs` (`cfg(windows)` via WebView2 `PrintToPdf` + override `DEGRAU_PDF_EXPORT_DIR` restrito ao canal teste; `cfg(not(windows))` com erro tipado `[pdf:pdf_export_unsupported]`).
- `src-tauri/src/commands/worksheets.rs`, `src-tauri/src/commands/mod.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/contracts.rs`: registro dos 3 comandos (55 contratos) e `total_seconds` opcional em `GradePlacementWorksheetPayload`.

### Frontend, Contratos, i18n e Sonda
- `src/lib/data/types.ts`, `worksheet-repository.ts`, `tauri-worksheet-repository.ts`, `mock-worksheet-repository.ts`, `mock-backend.ts`, `contracts.spec.ts` e 3 fixtures JSON em `src/lib/data/fixtures/contracts/`.
- `src/lib/ui/quotient-remainder.ts`: helpers puros (`composeQuotientRemainder`, `parsePastedQuotientRemainder`, `sanitizeDigitsOnly`).
- `src/lib/ui/WorksheetGradeForm.svelte` e `src/routes/worksheets/grade/+page.svelte`: **Tempo total** no topo (obrigatório em treino, opcional em nivelamento) e campos separados `[quociente] r [resto]`.
- `src/lib/ui/PlacementResultView.svelte`: exibição do tempo total opcional na tela e na versão imprimível.
- `src/routes/worksheets/pdf-render/+page.svelte` e `src/routes/+layout.svelte`: rota limpa sem chrome para renderização de `PrintableWorksheetDoc` / `AnswerKeyDoc` no `PrintToPdf`.
- `src/routes/worksheets/+page.svelte` e `src/routes/settings/+page.svelte`: botões **Salvar PDF** / **PDF do gabarito**, banners calmos com **Copiar caminho** e seção **PDFs** em Configurações.
- `src/lib/i18n/locales/pt-BR.json`: textos pt-BR completos.
- `scripts/pdf-export-probe.mjs`: sonda real no executável do canal teste no Windows.

---

## 4. Verificação

- **`pnpm verify` (14/14 passos):** **PASSOU** (`check-versions` = `0.15.0`, `check-channel`, `svelte-check` 0 erros/0 avisos, `prettier` + `eslint`, 0 cores hardcoded em 34 `.svelte`, Vitest, build + `check-no-mocks-in-build`, `check-offline`, `check-migrations`, `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace` — incluindo 55 contratos e `pdf_export_and_placement_time_tests`).
- **`pnpm test:e2e` (16/16 specs Playwright):** **PASSOU** (24.2 s, zero requisições externas e zero erros de página).
- **`git diff Cargo.lock`:** apenas 2 arestas em `degrau-app` (`webview2-com`, `windows-core`); **0 novos `[[package]]`**.

### Prova de Dependências (`git diff main..HEAD -- Cargo.lock`)

- O [ADR-0018](../decisions/0018-exportacao-pdf-webview2.md) foi criado **antes** da codificação.
- `src-tauri/Cargo.toml` adiciona `webview2-com = "=0.39.1"` e `windows-core = "=0.62.2"` em `[target.'cfg(windows)'.dependencies]`, fixando exatamente as versões já presentes como dependências transitivas do Tauri 2 no `Cargo.lock`.
- Diff exato do `Cargo.lock` (**0 novos blocos `[[package]]`**):

```diff
  "tracing-appender",
  "tracing-subscriber",
  "uuid",
+ "webview2-com",
+ "windows-core",
 ]
```

### Sonda Real no WebView2 (`node scripts/pdf-export-probe.mjs`)

Executada contra `D:\degrau-teste\degrau-app.exe` (canal teste, `DEGRAU_DATA_DIR` e `DEGRAU_PDF_EXPORT_DIR` temporários isolados, WebView2 `Edg/159.0.4402.55`, **0 requisições de rede externas**):

| Tipo | Arquivo gerado | Tamanho | Págs. | MediaBox (A4 ± 1 pt) | Texto extraível (ToUnicode) | Fontes embutidas / `√` |
| :--- | :--- | ---: | ---: | :---: | ---: | :--- |
| Treino em linha (`addition.01`) | `Soma_Nivel01_F-0001.pdf` | 43.512 B | 1 | `594.96 × 841.92 pt` | 383 chars | SegoeUI (4 subsets) |
| Treino armada (`addition.09`) | `Soma_Nivel09_F-0002.pdf` | 44.674 B | 1 | `594.96 × 841.92 pt` | 434 chars | SegoeUI (4 subsets); **19/19 respostas distintivas ausentes** |
| Chave de divisão (`division.03`) | `Divisao_Nivel03_F-0003.pdf` | 45.557 B | 1 | `594.96 × 841.92 pt` | 465 chars | SegoeUI (4 subsets); contém `resto` |
| Frações (`fractions.05`) | `Fracoes_Nivel05_F-0004.pdf` | 47.855 B | 1 | `594.96 × 841.92 pt` | 584 chars | SegoeUI (4 subsets) |
| Potências e raízes (`powers.12`) | `Potencias-e-Raizes_Nivel12_F-0005.pdf` | 50.688 B | 1 | `594.96 × 841.92 pt` | 774 chars | SegoeUI + **`DAAAAA+DegrauMath-Regular`**; **`√` (U+221A) extraído** |
| Nivelamento (`addition`) | `Nivelamento_Soma_F-0006.pdf` | 47.170 B | 2 | `594.96 × 841.92 pt` | 634 chars | SegoeUI (4 subsets) |
| Gabarito separado (`addition.09`) | `Soma_Nivel09_F-0002_Gabarito.pdf` | 25.607 B | 1 | `594.96 × 841.92 pt` | 323 chars | SegoeUI (2 subsets); contém `Gabarito` + respostas |

Todos os 7 arquivos passaram em: cabeçalho `%PDF-`, MediaBox A4 ± 1 pt, nº de páginas esperado, ausência de `tauri.localhost`, ausência de `http://localhost` e ausência de data/hora de cabeçalho do navegador.

### Robustez Comprovada

- **(a) Cancelamento da escolha de pasta:** em `src-tauri/src/commands/pdf.rs::export_worksheet_pdfs`, `pick_folder_dialog` retorna `Ok(None)` **antes** de `validate_export_target_dir` e do loop de `render_route_to_pdf`; nenhuma janela oculta é criada e nenhum processo órfão é iniciado.
- **(b) 5 folhas seguidas sem vazamento (medido em `scripts/pdf-export-probe.mjs`):**
  - Targets CDP: `antes = 1`, `depois = 1`, `leakedExportTargets (/worksheets/pdf-render) = 0`.
  - Processos `msedgewebview2.exe` (da pasta isolada da sonda): `antes = 6`, `depois = 6` (**0 processos vazados**).
- **(c) Pasta inexistente, arquivo comum ou sem permissão/espaço:** `validate_export_target_dir` testa a escrita real via arquivo temporário `.degrau-pdf-write-check-*.tmp` (e remove imediatamente) **antes** de abrir qualquer janela WebView2, devolvendo mensagem calma em pt-BR sem travar (`commands::pdf::tests::validate_export_target_dir_handles_missing_file_and_writable_dir_calmly`).
- **(d) `DEGRAU_PDF_EXPORT_DIR` restrito ao canal teste:** `commands::pdf::tests::pdf_export_dir_override_is_strictly_ignored_in_prod_channel` prova que com `is_prod_channel(Some("prod"), false)` a variável é ignorada (`Ok(None)` e nenhuma pasta é criada); no canal teste, exige caminho absoluto.
- **(e) Zero rede e offline:** `scripts/check-offline.js` e `scripts/check-channel.js` verdes; `0` requisições externas em Playwright (`16/16`) e na sonda WebView2 real.
- **(f) Folha do aluno nunca contém resposta:** verificado na sonda real varrendo o texto ToUnicode extraído de `Soma_Nivel09_F-0002.pdf` contra **19 respostas distintivas** do gabarito real (`0` ocorrências e `"Gabarito"` ausente), enquanto `Soma_Nivel09_F-0002_Gabarito.pdf` contém `"Gabarito"` e as respostas.

### Binário de Teste (`D:\degrau-teste\degrau-app.exe`)

- **Canal:** teste (`pnpm tauri build --no-bundle`, sem `DEGRAU_CHANNEL`)
- **SHA-256 (origem = cópia):** `78707622187C7EE8D93AB612C6FE31880519EE1CCF1B3AC561A65544A2D2EB8F`
- **Prova estática de `"Degrau (teste)"`:** sequência UTF-8 `(teste)` localizada no binário no offset `344424`.
- `D:\degrau-teste\Degrau-Teste.bat` mantido inalterado; `%APPDATA%\com.degrau.desktop` não tocado.

---

## 5. Matriz de Cobertura (Item -> Teste)

| Requisito (PR A + Complemento) | Teste(s) que cobrem |
| :--- | :--- |
| ADR-0018 e zero crates novos no `Cargo.lock` | `docs/decisions/0018-exportacao-pdf-webview2.md`, `git diff Cargo.lock` (0 novos `[[package]]`), `scripts/check-offline.js` |
| `capabilities/default.json` mantém `["core:default"]` | `scripts/check-offline.js` (`checkCapabilities`) |
| `pdf_file_name`: 9 trilhas × todas as etapas, nivelamento, gabarito, ASCII, sem espaços/acentos/nome de aluno/caracteres inválidos Windows | `crates/store-sqlite/tests/pdf_export_and_placement_time_tests.rs::pdf_file_name_covers_all_tracks_stages_placement_answer_key_and_windows_safety` (212 casos) |
| Um PDF por folha e gabarito em PDF separado; sobrescrita de arquivo | `scripts/pdf-export-probe.mjs`, `e2e/pdf-and-grade-ux.spec.ts`, `crates/core/src/services/worksheets.rs::plan_pdf_export` |
| Comandos IPC `export_worksheet_pdfs`, `get_pdf_export_folder`, `choose_pdf_export_folder` e erro `[pdf:pdf_export_unsupported]` fora do Windows | `src-tauri/src/contracts.rs` (55 contratos), `src/lib/data/contracts.spec.ts`, compilação CI Ubuntu + Windows |
| Seção **PDFs** em Configurações (`Alterar pasta`, `Copiar caminho`, sem Explorer/opener) | `e2e/pdf-and-grade-ux.spec.ts`, `scripts/check-offline.js` |
| Botões **Salvar PDF** (prévia + Ver folhas) e **PDF do gabarito** (Ver folhas), banner calmo com **Copiar caminho** | `e2e/pdf-and-grade-ux.spec.ts` |
| `DEGRAU_PDF_EXPORT_DIR` aceito apenas no canal teste (`!is_prod_channel`) | `src-tauri/src/commands/pdf.rs::tests::pdf_export_dir_override_is_strictly_ignored_in_prod_channel`, `scripts/check-channel.js`, `scripts/pdf-export-probe.mjs` |
| Robustez: pasta inexistente/arquivo/sem permissão falha com mensagem calma sem abrir janela oculta; cancelamento não cria janela | `src-tauri/src/commands/pdf.rs::tests::validate_export_target_dir_handles_missing_file_and_writable_dir_calmly`, `src-tauri/src/commands/pdf.rs::export_worksheet_pdfs` |
| WebView2 `PrintToPdf` real (7 tipos: linha, armada, chave, frações, potências/raízes, nivelamento, gabarito): `%PDF-`, MediaBox A4 ± 1 pt, nº de páginas, texto extraível ToUnicode, `DegrauMath` + `√`, sem `tauri.localhost`/data/hora, 0 respostas na folha do aluno e 0 vazamentos em 5 folhas seguidas | `scripts/pdf-export-probe.mjs` (7/7 verde + 5-folhas leak check 0/0 no `Edg/159.0.4402.55`) |
| Tempo total no topo da correção: obrigatório no treino, opcional no nivelamento | `src/lib/ui/pdf-and-grade-ux.spec.ts`, `e2e/pdf-and-grade-ux.spec.ts` |
| `total_seconds` opcional em `placement_grading:<id>`, exibido no resultado, retrocompatível com JSON antigo e preservado em backup/restauração | `crates/store-sqlite/tests/pdf_export_and_placement_time_tests.rs` (2 testes), `src/lib/ui/pdf-and-grade-ux.spec.ts`, `e2e/pdf-and-grade-ux.spec.ts` |
| Campos separados `[quociente] r [resto]` em `quotient_remainder` (treino e nivelamento, modo Digitar), `aria-label` Quociente/Resto, submissão `"q r resto"` sem alterar core | `src/lib/ui/pdf-and-grade-ux.spec.ts`, `e2e/pdf-and-grade-ux.spec.ts` |
| Atalhos `r`/`R`/espaço no quociente -> foco no resto; `Enter` `q -> r -> próxima`; colagem `"5 r 2"`/`"5r2"`/`"5 R 2"` | `src/lib/ui/pdf-and-grade-ux.spec.ts` (helpers + DOM), `e2e/pdf-and-grade-ux.spec.ts` |
| Demais `answer_kind`, modo **Marcar**, `/block` e `/placement` sem regressão | `src/lib/ui/pdf-and-grade-ux.spec.ts`, `pnpm test:e2e` (16/16) |

---

## 6. Como Testar (`Degrau-Teste.bat`)

1. Feche qualquer janela aberta do Degrau e abra `D:\degrau-teste\Degrau-Teste.bat` (confira **"Degrau (teste)"** no título).
2. Vá em **Configurações > PDFs**, clique em **Escolher pasta** e selecione uma pasta de teste (ex.: `D:\degrau-teste\pdfs`).
3. Em **Folhas**, gere uma folha de treino de **Divisão — Etapa 3** (`division.03`, com resto) e uma folha de **Nivelamento**; clique em **Salvar PDF** na prévia e em **PDF do gabarito** na lista **Ver folhas**. Abra os PDFs gerados e confira nome automático, A4 limpo e ausência de cabeçalho/rodapé do navegador.
4. Clique em **Corrigir** na folha `division.03` (modo **Digitar**): confira **Tempo total** no topo e os dois campos separados `[quociente] r [resto]`; teste digitar `5`, pressionar `r` ou espaço, digitar `2` e `Enter`, ou colar `7 r 1`.
5. Clique em **Corrigir** na folha de nivelamento: confira **Tempo total (opcional)** no topo, salve com ou sem tempo e abra **Ver detalhes**.

---

## 7. Pendências e Riscos

- Nenhuma pendência dentro do escopo do PR A.
- PR B (`feat/folhas-do-dia`), PR C (`feat/relatorio-para-ia`) e o release `0.16.0` aguardam a revisão e aprovação explícita deste PR pelo Diretor.
