# Relatório de Release — Degrau `0.15.0`

- **Branch / Tag:** `release/0.15.0` → tag `v0.15.0` (após aprovação do Diretor)
- **Versão unificada:** `0.15.0` (`package.json`, `crates/core/Cargo.toml`, `crates/store-sqlite/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` — validada por `node scripts/check-versions.js`)
- **Motor / Esquema:** `ENGINE_VERSION = 6` (goldens `v1` a `v6` intactos), `schema_version = 4` (migrações `0001` a `0004` congeladas)
- **Capabilities / Offline:** `capabilities/default.json = ["core:default"]`, zero requisições externas, zero dependências novas

---

## 1. Estado Final do Aplicativo (`0.15.0`)

### Currículo: 9 Trilhas, 97 Etapas, 5 Formatos de Resposta
| Trilha | Etapas | Formatos de resposta | Pré-requisitos (liberáveis pelos pais) | Estilo de impressão |
| :--- | :--- | :--- | :--- | :--- |
| **Soma (`addition`)** | 9 (`01..09`) | `integer` | — | `01..04` em linha; `05..09` armada (`4×5`) |
| **Subtração (`subtraction`)** | 9 (`01..09`) | `integer` | — | `01..04` em linha; `05..09` armada (`4×5`) |
| **Multiplicação (`multiplication`)** | 7 (`01..07`) | `integer` | — | `01..05` em linha; `06..07` armada (`4×5`) |
| **Divisão (`division`)** | 5 (`01..05`) | `integer`, `quotient_remainder` | — | `01` em linha; `02..05` chave (`4×5`; `03`,`05` com `resto`) |
| **Múltiplos e Divisores (`factors`)** | 8 (`01..08`) | `integer` | `multiplication >= 05`, `division >= 02` | em linha (`2×10`, inclui lacunas) |
| **Frações (`fractions`)** | 16 (`01..16`) | `integer`, `fraction`, `mixed` | `factors >= 03`, `division >= 02` | em linha (`2×10`, frações empilhadas `16 pt`) |
| **Decimais (`decimals`)** | 16 (`01..16`) | `integer`, `decimal`, `fraction` | `addition >= 07`, `subtraction >= 07`, `multiplication >= 06`, `division >= 03` | `05..09` armada vírgula alinhada; `12..13` armada à direita; demais em linha |
| **Porcentagem (`percent`)** | 15 (`01..15`) | `integer`, `decimal`, `fraction` | `decimals >= 03`, `fractions >= 03`, `multiplication >= 06`, `division >= 03` | em linha (`2×10`) |
| **Potências e Raízes (`powers`)** | 12 (`01..12`) | `integer` | `multiplication >= 06`, `division >= 03` | em linha (`2×10`, expoente `<sup>` e glifo `√` `DegrauMath`) |
| **Total** | **97 etapas** | **5 formatos** | — | **74 em linha · 19 armadas · 4 chave** |

### Impressão em A4 Retrato (ADR-0015 e ADR-0016)
- **Papel único A4 Retrato (`210 × 297 mm`):** `@page sheet { size: A4 portrait; margin: 0; }` com padding seguro de `10 mm` (`190 × 276,5 mm` úteis), P&B estrito, fonte `16 pt` em todas as 97 etapas sem estouro.
- **Cabeçalho estilo Kumon:** marca, data, aluno, etapa (omitida em nivelamento), `Início / Fim / Tempo total`, código em caixa (`F-XXXX`), `Tempo-alvo: N min` (calculado no core com o Ritmo do aluno) e caixa `Acertos ___ / N`, com `8 mm` de respiro antes das questões (`3,5 mm` + caixa `Exemplo` `14 mm` + `5,5 mm` quando há exemplo).
- **Contas em linha (`2×10`):** grade `subgrid` por coluna (`=` e linhas de resposta alinhados com `<= 0,5 px`, número a `2,5 mm` da conta), caixas de lacuna `>= 12 × 8 mm` e algarismos uniformes em frações.
- **Contas armadas e divisão na chave (`4×5`):** 20 contas em **1 única folha A4**, espaço livre `>= 32 mm` em multiplicação `2×2` (`>= 28 mm` garantido mesmo com caixa `Exemplo`), vírgulas alinhadas em `decimals.05..09`, chave no padrão brasileiro com `>= 35 mm` de trabalho e caixa `"resto"` em `division.03` e `05`.
- **Nivelamentos mistos (`planMixedPrintPages`):** respeitam o estilo de cada etapa sem expor `stage_id`, resposta ou `error_tags` no DTO de impressão e sem aumentar o número de páginas (`addition`/`subtraction`: 2p; `multiplication`: 2p; `division`: 1p; `decimals`: 4p). Botão **"Parou aqui"** nos modos *Digitar* e *Marcar* da correção do nivelamento.
- **Resultado do nivelamento (ADR-0017, PR #22):** ao corrigir uma folha de nivelamento (modos *Digitar* e *Marcar*, inclusive `"Parou aqui"`), o status por questão é salvo na mesma transação em `setting` (`placement_grading:<worksheet_id>`), sem migração SQLite e sem criar `block_result`/`attempt`. A tela **"Resultado do nivelamento — `<trilha>`"** exibe data, código, ponto de partida, tabela por etapa (`dominada`, `para treinar`, `parou aqui`), lista **"Contas para rever"** (erradas e não feitas separadas, com `FractionText`) e impressão A4 retrato P&B em **1 página exata** (`@page placementresult`, `margin: 0`, `padding: 15mm`), acessível por *Corrigir folhas* (`Ver detalhes`), *Ver folhas* (`Ver resultado`), *Home* (`Ponto de partida em dd/mm · Ver nivelamento`) e *Painel dos Pais* (`Ver nivelamento`, protegido por PIN quando configurado). Folhas antigas sem detalhe exibem apenas a etapa final com texto calmo. Os detalhes também acompanham o backup e a restauração.
- **Folha de lembretes (Fase 16):** 1–2 páginas A4 Retrato P&B com nome e exemplo de cada etapa nas 5 trilhas com exemplos (`factors`, `fractions`, `decimals`, `percent`, `powers`), acessível em *Ponto de partida* e *Gerar folhas*.
- **Sonda no WebView2 real (`Edg/158.0.4370.33`, `scripts/print-probe.mjs`):** **9/9 verde** (MediaBox `594,96 × 841,92 pt`, `0` estouros, `0,00 px` divergência de alinhamento, `32,52 mm` livres em `multiplication.07`, `35,76 mm` em `division.03`).

### Ritmo, Painel dos Pais e Backup/Restauração
- **Ritmo de tempo por aluno:** `100%`, `125%`, `150%` e `200%`, ajustando a meta de tempo por questão e o tempo-alvo das folhas sem alterar as regras de maestria (`>= 90%` avança, `80%..89%` repete, `< 80%` volta 1 degrau).
- **Painel dos Pais (`/panel`):** PIN de 4–6 dígitos com Argon2id, código de recuperação de 12 caracteres exibido uma única vez, bloqueio progressivo (`1 → 5 → 15 → 60 min`), expiração após 10 min de inatividade, guarda de PIN em *Arquivar aluno* e *Restaurar backup*, liberação manual de trilhas, histórico detalhado por bloco e relatório imprimível A4.
- **Backup, restauração e integridade (`fix/backup-sigbus`, PR #20):**
  - Exportação atômica via `VACUUM INTO` em `.tmp` + rename.
  - Inspeção somente leitura em `SqliteConnection` direta (`conn.close().await`, `mmap_size = 0`, `immutable` quando sem `-wal`).
  - `close_db_pool` determinístico (`PRAGMA wal_checkpoint(TRUNCATE)` + drenagem até `pool.size() == 0`), chamado também em `tauri::RunEvent::Exit`.
  - Consolidação WAL via `VACUUM INTO` em `apply_pending_restore` quando há `-wal` real não vazio antes de criar `.pre-restore`.
  - Compatibilidade validada com fixture binária sintética v4 gerada pelo código anterior (`0.12.0–0.14.0`) + **200/200 execuções verdes no Ubuntu CI**.

### Canal de Build e Proteção de Dados (ADR-0010)
- **Canal `prod`:** exclusivo de `pnpm build:installer` (`DEGRAU_CHANNEL=prod`, verificado por `scripts/check-channel.js`), armazena dados em `%APPDATA%\com.degrau.desktop\degrau.db`, título `"Degrau"`, exibe `Canal: produção` em *Configurações → Sobre*.
- **Canal `teste`:** todos os demais builds (`pnpm tauri dev`, `pnpm tauri build --no-bundle`, CI), armazena dados em `com.degrau.desktop.dev` (ou `DEGRAU_DATA_DIR`), título `"Degrau (teste)"`, exibe `Canal: teste`.

### Limitações Conhecidas
1. **WebView2 residual (Microsoft):** o componente WebView2 do Windows pode fazer conexões de telemetria/atualização próprias com a Microsoft fora do controle do app; nenhum dado do Degrau é transmitido ([ADR-0006](../decisions/0006-trafego-residual-webview2-e-argumentos-navegador.md)).
2. **Backups sem criptografia em repouso:** `degrau.db` e os arquivos `.db` exportados são SQLite padrão; o PIN protege o acesso via interface ([ADR-0007](../decisions/0007-hash-pin-argon2id-e-modelo-de-ameaca.md)), não criptografa o arquivo.
3. **Diálogo nativo de impressão do Windows:** na primeira impressão, o usuário deve desmarcar **"Cabeçalhos e rodapés"** em *Mais configurações* (o Windows memoriza a preferência depois; o app também neutraliza `document.title = "\u00A0"` e URL `"/"` durante `window.print()`).
4. **Nivelamentos legados (anteriores ao PR #22):** folhas de nivelamento corrigidas antes da `0.15.0` não possuem o detalhe por questão salvo em `setting` e exibem apenas a etapa final com aviso calmo (sem link na Home).
5. **Escopo curricular futuro:** potências de frações/decimais, inteiros negativos, expressões numéricas gerais, equações simples e problemas com texto ficam para fases posteriores.

---

## 2. Documentação Entregue nesta Release

- [`README.md`](../../README.md) — instalação `0.15.0`, primeiro uso, impressão A4 e backup.
- [`docs/guia-de-uso.md`](../guia-de-uso.md) — guia prático curto para a família.
- [`docs/teste-real.md`](../teste-real.md) e [`docs/feedback-teste-real.md`](../feedback-teste-real.md) — roteiro de 14 dias e ficha de feedback atualizados para `0.15.0`.
- [`docs/05-roadmap.md`](../05-roadmap.md) e [`docs/relatorios/README.md`](README.md) — atualizados.

---

## 3. Verificação Final, Tag, Instaladores Oficiais (`prod`) e Executável de Teste

### Merge, CI da `main` e Tag
- **PR #21 (`release/0.15.0` → `main`):** mergeado no commit `8d13405`.
- **Tag oficial:** `v0.15.0` criada e enviada em `8d13405`.
- **CI da `main` ([Run `48792622750`](https://github.com/FarrofaDeBacon/degrau/actions/runs/48792622750)):** **3/3 verde**
  - `Verify & E2E (ubuntu-latest)` — pass (`5m35s`, Job `150009407250`)
  - `Verify & E2E (windows-latest)` — pass (`17m11s`, Job `150009407738`)
  - `Build Tauri Desktop (windows-latest)` — pass (`5m48s`, Job `150009407910`)
- **Portão local:** `pnpm verify` (`14/14`, versão `0.15.0`, 52 contratos IPC, 85/85 Vitest), `pnpm test:e2e` (`15/15`).

### Instaladores Oficiais `0.15.0` (Canal `prod` via `pnpm build:installer`)
Gerados exclusivamente via `pnpm build:installer` (sem executar nem instalar o binário `prod` ou os instaladores) e copiados para `D:\degrau-instaladores\0.15.0\`, com conferência de hash **origem === cópia**:

| Artefato | Tamanho (bytes) | SHA-256 (original em `target/release/bundle/`) | SHA-256 (cópia em `D:\degrau-instaladores\0.15.0\`) | Conferência |
| :--- | ---: | :--- | :--- | :--- |
| `Degrau_0.15.0_x64_pt-BR.msi` | `8.630.272` | `08268C865CF473C3B4B22EDD3C8346960C0312EC70F60C3BC23E1CE3F7CBE29F` | `08268C865CF473C3B4B22EDD3C8346960C0312EC70F60C3BC23E1CE3F7CBE29F` | **Idêntico** |
| `Degrau_0.15.0_x64-setup.exe` | `6.249.276` | `16F11ADECB9AF045224D79C08AF5E2F54F581B45D2030A88F72E1FCE880ED5C6` | `16F11ADECB9AF045224D79C08AF5E2F54F581B45D2030A88F72E1FCE880ED5C6` | **Idêntico** |

### Provas de Canal `prod`
1. **Log efetivo do script (`pnpm build:installer`):**
   - `$ node scripts/build-installer.js`
   - `Compilando instalador oficial do Degrau (DEGRAU_CHANNEL=prod)...`
   - `Compiling degrau-app v0.15.0 (D:\degrau\src-tauri)` → `Finished 2 bundles` (`msi` 8.23 MiB, `nsis` 5.96 MiB).
2. **Testes Rust da resolução de diretório e regra estrita de canal (`cargo test -p degrau-app`):** **3/3 pass**
   - `tests::build_channel_and_window_title_follow_strict_prod_rule ... ok`
   - `tests::resolve_app_data_dir_pure_channel_matrix_without_touching_real_disk ... ok`
   - `tests::resolve_app_data_dir_rejects_existing_file_in_temp_dir ... ok`
3. **Inspeção estática do binário `prod` (`target/release/degrau-app.exe`, `19.412.480` bytes, `SHA-256 = 580AC2D9A7B5DA9D2A4EA5F76EAF8E3138B5C0E606008182345FBA1C8DDF7559`):**
   - `Degrau (teste)` em UTF-8: **ausente** (`indexOf = -1`)
   - `Degrau (teste)` em UTF-16LE: **ausente** (`indexOf = -1`)
   - `(teste)` em UTF-8: **ausente** (`indexOf = -1`)

### Executável de Teste `0.15.0` (Canal `teste`)
Compilado via `pnpm tauri build --no-bundle` (sem `DEGRAU_CHANNEL`) e copiado para `D:\degrau-teste\degrau-app.exe` (`D:\degrau-teste\Degrau-Teste.bat` mantido inalterado; `%APPDATA%\com.degrau.desktop` não tocado):

- **Tamanho:** `19.411.968` bytes
- **SHA-256 (origem = cópia):** `617CE50B7B8FFE08FC626637142C7489D9D99E70433B47BDBC0FA387F838A766`
- **Prova estática de `"Degrau (teste)"`:** presente em `.text` no offset `310872` via imediatos x86-64 sobrepostos (`48 b8 " (teste)"` + `48 b8 "Degrau ("`), compondo exatamente a string `"Degrau (teste)"` (canal `test`).
