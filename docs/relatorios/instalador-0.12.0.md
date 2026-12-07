# Registro de Build — Instaladores Oficiais Degrau `0.12.0`

- **Data:** 2026-12-06
- **Commit base (`main`):** `f854585` (merge do PR #14 — `chore/canal-de-build`)
- **CI da `main` antes do build:** run `47726566853` — **3/3 verde** (`Build Tauri Desktop (windows-latest)` 4m1s, `Verify & E2E (windows-latest)` 7m19s, `Verify & E2E (ubuntu-latest)` 3m57s)
- **Tag:** nenhuma nova tag criada (PR #14 é `chore`; versão permanece `0.12.0`, última tag de fase `v0.12.0-fase11`)
- **Comando oficial executado:** `pnpm build:installer` (exclusivo de `scripts/build-installer.js`, canal `DEGRAU_CHANNEL=prod`)

## 1. Artefatos Gerados e SHA-256

| Instalador | Caminho | Tamanho | SHA-256 |
| --- | --- | --- | --- |
| **NSIS (`.exe`)** | `D:\degrau\target\release\bundle\nsis\Degrau_0.12.0_x64-setup.exe` | 6.173.535 bytes (5,89 MiB) | `2C45A93C22B236DD31B18FBE4AC99C60555AF937C8852F982A8A7270210E5C4E` |
| **MSI (`.msi`)** | `D:\degrau\target\release\bundle\msi\Degrau_0.12.0_x64_pt-BR.msi` | 8.388.608 bytes (8,00 MiB) | `6DAA621C5E666BB2BF98AD83C592904FFF7EBD785E3E4B941E4FB7E1BADD0998` |

> **Restrição cumprida:** nem os instaladores nem o binário gerado (`D:\degrau\target\release\degrau-app.exe`) foram instalados ou executados nesta máquina pelo agente. `%APPDATA%\com.degrau.desktop` não foi tocado. A instalação e a validação visual em produção ficam a cargo do Diretor.

## 2. Evidências Coletadas Sem Executar o Binário

### 2.1. Log de `pnpm build:installer` com `DEGRAU_CHANNEL=prod` efetivo

```text
$ node scripts/build-installer.js
Compilando instalador oficial do Degrau (DEGRAU_CHANNEL=prod)...
$ tauri build
...
   Compiling degrau-core v0.12.0 (D:\degrau\crates\core)
   Compiling degrau-app v0.12.0 (D:\degrau\src-tauri)
   Compiling degrau-store-sqlite v0.12.0 (D:\degrau\crates\store-sqlite)
    Finished `release` profile [optimized] target(s) in 1m 01s
       Built application at: D:\degrau\target\release\degrau-app.exe
        Info Patching D:\degrau\target\release\degrau-app.exe with bundle type information: msi
        Info Target: x64
     Running light to produce D:\degrau\target\release\bundle\msi\Degrau_0.12.0_x64_pt-BR.msi
        Info Patching D:\degrau\target\release\degrau-app.exe with bundle type information: nsis
        Info Target: x64
     Running makensis to produce D:\degrau\target\release\bundle\nsis\Degrau_0.12.0_x64-setup.exe
    Finished 2 bundles at:
        D:\degrau\target\release\bundle\msi\Degrau_0.12.0_x64_pt-BR.msi (8.00 MiB)
        D:\degrau\target\release\bundle\nsis\Degrau_0.12.0_x64-setup.exe (5.89 MiB)
```

Inspeção estática (somente leitura) de `D:\degrau\target\release\degrau-app.exe`:
- String `"Degrau (teste)"` presente no binário: **`False`** (ramo eliminado em tempo de compilação pelo otimizador porque `BUILD_CHANNEL_RAW == Some("prod")` e `!cfg!(debug_assertions)`).
- Strings `"DEGRAU_DATA_DIR"` e `"com.degrau.desktop"` presentes: **`True`**.

### 2.2. Verificador de canal (`scripts/check-channel.js`) e testes Rust de resolução

Comando executado: `node scripts/check-channel.js; cargo test -p degrau-app --lib`

```text
OK: somente "build:installer" (scripts/build-installer.js) define DEGRAU_CHANNEL="prod"; nenhum outro script ou workflow de CI usa canal de produção.
running 6 tests
test tests::build_channel_and_window_title_follow_strict_prod_rule ... ok
test tests::resolve_db_path_uses_degrau_db_inside_app_dir ... ok
test tests::map_core_err_hides_transient_details ... ok
test tests::resolve_app_data_dir_pure_channel_matrix_without_touching_real_disk ... ok
test tests::resolve_app_data_dir_rejects_existing_file_in_temp_dir ... ok
test contracts::tests::all_registered_commands_have_valid_json_fixtures ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Os testes comprovam (sem tocar no disco real) que:
- Somente `release` + `DEGRAU_CHANNEL == "prod"` resolve para `com.degrau.desktop`, título `"Degrau"` e `channel == "prod"`.
- Qualquer outro valor (ausente, `""`, `"dev"`, `"test"`, `"PROD"`, `"prod "`) ou qualquer build `debug` resolve para `com.degrau.desktop.dev`, título `"Degrau (teste)"` e `channel == "test"`.
- `DEGRAU_DATA_DIR` mantém precedência máxima e recusa caminhos vazios, relativos, iguais/internos ao diretório real ou arquivos existentes.

### 2.3. Estado do build local de teste (`D:\degrau-teste\degrau-app.exe`)

- **Caminho:** `D:\degrau-teste\degrau-app.exe`
- **Tamanho:** 19.194.368 bytes
- **Última modificação:** `2026-12-06T12:02:11.3534133-03:00`
- **SHA-256:** `F33C176207862672ACBF2AC968607BCEABE9EACE81B45A695D3F07C49AEAA046`
- **Confirmação de integridade:** o arquivo em `D:\degrau-teste\` **não foi sobrescrito** por `pnpm build:installer` e permanece acompanhado de `D:\degrau-teste\Degrau-Teste.bat` (`DEGRAU_DATA_DIR=D:\degrau-teste\dados` e `WEBVIEW2_USER_DATA_FOLDER=D:\degrau-teste\dados\webview2`).
- **Observação transparente:** esse executável em `D:\degrau-teste\degrau-app.exe` é o build anterior ao PR #14 (compilado em `5bb9f12`, `v0.12.0-fase11`), portanto **ainda não contém** o código do canal em tempo de compilação (`Has 'Degrau (teste)': False`, `Has 'Canal: teste': False`) — seu isolamento atual depende exclusivamente do atalho `D:\degrau-teste\Degrau-Teste.bat`. Ele foi mantido intocado porque esta etapa autorizou apenas `pnpm build:installer`; se desejar atualizá-lo para o canal `teste` pós-PR #14 (`"Degrau (teste)"` / `"Canal: teste"`), basta autorizar um `pnpm tauri build --no-bundle` + cópia para `D:\degrau-teste\`.

## 3. O Que NÃO Foi Executado Pelo Agente

- Instalação do `.msi` ou `.exe` no Windows.
- Execução do binário de produção (`D:\degrau\target\release\degrau-app.exe`) ou validação visual de `"Canal: produção"` e título `"Degrau"` no app instalado.
