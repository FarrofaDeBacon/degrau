# ADR-0018: Exportação Direta de Folhas em PDF via WebView2 (`PrintToPdf`)

- **Status:** Aceito
- **Data:** 2026-12-18
- **Branch:** `feat/pdf-folhas` (PR A, versão `0.15.0`, pré-release `0.16.0`)

## Contexto

No uso real em família, os pais frequentemente precisam enviar folhas de treino ou nivelamento por e-mail/mensagem (ou imprimir em outro computador) sem passar pelo diálogo nativo de impressão do Windows nem renomear arquivos manualmente. Além disso, o diálogo de impressão pode introduzir cabeçalhos/rodapés do navegador se o usuário esquecer de desmarcar a opção.

Requisitos definidos pelo Diretor:
- Salvar **um arquivo PDF por folha** (e o gabarito sempre em arquivo PDF separado, nunca junto à folha do aluno), com nome padronizado gerado no core (ASCII, sem espaços, sem acentos e sem nome do aluno).
- Manter o aplicativo **100% offline**, `capabilities/default.json = ["core:default"]`, diálogos nativos abertos exclusivamente pelo Rust (nenhum caminho local enviado pelo frontend), **sem migração SQLite** (`schema_version = 4` congelado) e **sem adicionar nenhum crate novo ao `Cargo.lock`**.
- Compatibilidade total com o CI multiplataforma (`ubuntu-latest` e `windows-latest`).

## Decisões

1. **WebView2 `ICoreWebView2_7::PrintToPdf` no Windows (`cfg(windows)`):**
   - `src-tauri/Cargo.toml` referencia `webview2-com = "=0.39.1"` e `windows-core = "=0.62.2"` em `[target.'cfg(windows)'.dependencies]`, reutilizando **exatamente** as versões já existentes no `Cargo.lock` (dependências transitivas do Tauri 2), com **zero crates novos** no lockfile.
   - O comando `export_worksheet_pdfs(worksheet_ids, kind: "sheet" | "answer_key")` cria, para cada folha, uma janela Tauri auxiliar oculta (`visible(false)`, `skip_taskbar(true)`, `inner_size(794.0, 1123.0)`, rótulo `pdf-export-<uuid>`) reutilizando exatamente o mesmo `additionalBrowserArgs` da janela principal (`tauri.conf.json`) — exigido pelo WebView2 para compartilhar o mesmo `user_data_folder` sem `HRESULT 0x8007139F` (`ERROR_INVALID_STATE`) e para preservar o isolamento offline (`--host-resolver-rules`). Em `src-tauri/capabilities/default.json`, `"windows"` passa a `["main", "pdf-export-*"]`, mantendo `"permissions": ["core:default"]` inalterado. A janela carrega `/worksheets/pdf-render?id=<id>&kind=<sheet|answer_key>&token=<token>`, reutilizando integralmente `PrintableWorksheetDoc` e `AnswerKeyDoc` (tipografia, frações, contas armadas, chave de divisão, expoentes e glifo `√` idênticos à impressão).
   - A rota interna aguarda `document.fonts.ready` e a pintura (com fallback curto quando `document.hidden === true`, pois o Chromium pausa `requestAnimationFrame` em janelas ocultas), e então emite o evento `"print-ready"` com o token da exportação.
   - O Rust recebe `"print-ready"` (com timeout de segurança) e invoca `ICoreWebView2_7::PrintToPdf` via `webview.with_webview(...)`, com `ICoreWebView2PrintSettings` criados por `ICoreWebView2Environment6::CreatePrintSettings()`:
     - Orientação: Retrato (`COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT`);
     - Tamanho: A4 exato (`210 mm × 297 mm` = `8.2677165 in × 11.6929134 in`);
     - Margens: `0.0` em todos os lados (a folha aplica o padding interno de `10 mm` ou `15 mm` via CSS);
     - Escala: `1.0` (`100%`);
     - `ShouldPrintHeaderAndFooter = false` (elimina garantidamente URL `tauri.localhost`, título e data/hora);
     - `ShouldPrintBackgrounds = false` (P&B limpo).
   - Ao concluir (ou em caso de erro), a janela auxiliar é destruída imediatamente.
   - Em sistemas fora do Windows (`#[cfg(not(windows))]`), o comando retorna erro tipado `[pdf:pdf_export_unsupported]`, mantendo o CI Ubuntu verde e o código limpo.

2. **Pasta de destino persistida em `setting` e diálogo nativo no Rust:**
   - A pasta escolhida é persistida em `setting` sob a chave `pdf_export_dir` (preservada em backup/restauração, sem migração SQL).
   - Comandos `get_pdf_export_folder()` e `choose_pdf_export_folder()` usam `tauri-plugin-dialog` (`pick_folder`) no Rust. Na primeira exportação sem pasta configurada (ou se a pasta salva não existir mais), `export_worksheet_pdfs` abre o seletor nativo; se o usuário cancelar, devolve `Ok(None)`.
   - **Override exclusivo do canal teste:** apenas em builds do canal teste (`!is_prod_channel`), a variável de ambiente `DEGRAU_PDF_EXPORT_DIR` (quando absoluta e fora do diretório real de dados) substitui o seletor de pasta para permitir validação automatizada no WebView2 real via `scripts/pdf-export-probe.mjs`. Em builds `prod`, a variável é completamente ignorada.

3. **Nomenclatura determinística no Core (`pdf_file_name`):**
   - Função pura em `degrau_core`: ASCII puro, sem espaços, sem acentos e sem nome do aluno:
     - Folha de treino: `<Operacao>_Nivel<NN>_<F-xxxx>.pdf` (ex.: `Soma_Nivel05_F-0012.pdf`);
     - Folha de nivelamento: `Nivelamento_<Operacao>_<F-xxxx>.pdf` (ex.: `Nivelamento_Fracoes_F-0094.pdf`);
     - Gabarito: mesmo nome com sufixo `_Gabarito` antes de `.pdf` (ex.: `Soma_Nivel05_F-0012_Gabarito.pdf`).
   - Arquivo existente com o mesmo nome na pasta de destino é sobrescrito.

4. **Sem abrir Explorer / sem plugin adicional:**
   - Não é adicionado `tauri-plugin-opener` ou similar. O app informa a pasta e os nomes dos arquivos salvos com botão **"Copiar caminho"**.

## Consequências

- Exportação 100% offline, fiel ao layout A4 de impressão e livre de cabeçalhos/rodapés do navegador.
- Zero crates novos no `Cargo.lock`, `capabilities = ["core:default"]` preservado e nenhuma migração SQLite necessária.
- Validação real no motor WebView2 garantida pelo script `scripts/pdf-export-probe.mjs` no canal teste.
