# Degrau

Programa de PC, instalável, de treino de matemática por **maestria progressiva** (Modo Tela e Modo Papel com impressão A4 e correção no aplicativo). **Seus dados ficam só neste computador. O Degrau não usa internet.**

> **Nota sobre o Windows WebView2:** O componente WebView2 do Windows, fora do controle do Degrau, pode fazer conexões próprias com a Microsoft; nenhum dado do Degrau é enviado. Veja [`ADR-0006`](docs/decisions/0006-trafego-residual-webview2-e-argumentos-navegador.md).

## Stack

- **Desktop & Backend**: Tauri 2 + Rust Workspace (`crates/core`, `crates/store-sqlite`, `src-tauri`) + SQLite (WAL, `foreign_keys = ON`, migrações imutáveis)
- **Frontend**: SvelteKit 2 (`@sveltejs/adapter-static`) + Svelte 5 (runes) + TypeScript strict + Tailwind 4 (tokens OKLCH claro/escuro) + `svelte-i18n` (`pt-BR`)
- **Qualidade & Testes**: `pnpm verify`, Vitest + `@testing-library/svelte`, Playwright, `cargo fmt`, `cargo clippy`, `cargo test`

## Pré-requisitos

- **Node.js** 22+
- **pnpm** 12+
- **Rust** stable (`rustup`, `cargo`, `rustfmt`, `clippy`)
- **Windows 10/11**: Microsoft Edge WebView2 e Visual Studio C++ Build Tools
- **Linux (Ubuntu/Debian)**: `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

## Setup Inicial

```bash
git config core.hooksPath .githooks
pnpm install
```

## Desenvolvimento

- **Isolamento obrigatório de dados e canal de build (`DEGRAU_DATA_DIR` e `DEGRAU_CHANNEL` — [`ADR-0010`](docs/decisions/0010-isolamento-dados-dev-e-instancia-unica.md)):**
  - Qualquer validação local com binário desktop (debug ou release) **deve** definir `DEGRAU_DATA_DIR` apontando para um diretório temporário absoluto (nunca `%APPDATA%\com.degrau.desktop`).
  - Por segurança estrutural, **qualquer build que não saiu de `pnpm build:installer`** (seja `pnpm tauri dev`, `pnpm tauri build --no-bundle` ou CI) é compilado no **canal de teste**: sem `DEGRAU_DATA_DIR`, usa automaticamente `com.degrau.desktop.dev` (nunca o diretório real), exibe **`Degrau (teste)`** no título da janela e informa **`Canal: teste`** em **Configurações → Sobre**.
  - Se o Degrau instalado estiver aberto, o plugin de instância única impede abrir uma segunda instância simultânea; feche o app instalado apenas quando a validação desktop for imprescindível e nunca apague ou altere `%APPDATA%\com.degrau.desktop`.
- **Aplicativo desktop completo (Tauri + SvelteKit):**
  ```powershell
  $env:DEGRAU_DATA_DIR = "$env:TEMP\degrau-dev"
  pnpm tauri dev
  ```
- **Somente interface web em modo DEV (com mocks em memória):**
  ```bash
  pnpm dev
  ```

## Verificação e Testes

Antes de qualquer commit ou push, execute o portão completo de qualidade:

```bash
pnpm verify
```

O comando executa, em sequência:

1. `node scripts/check-versions.js` (versão única entre `package.json`, workspace Cargo e `tauri.conf.json`)
2. `node scripts/check-channel.js` (somente `pnpm build:installer` define `DEGRAU_CHANNEL=prod`; nenhum outro script ou workflow de CI usa canal de produção)
3. `pnpm check` (`svelte-kit sync` + `svelte-check`)
4. `pnpm lint` (`prettier --check` + `eslint`)
5. `node scripts/check-no-hardcoded-colors.js`
6. `pnpm test:run` (Vitest + contratos IPC)
7. `pnpm build` (build estático de produção, sem mocks)
8. `node scripts/check-no-mocks-in-build.js`
9. `node scripts/check-offline.js` (ausência de rede na CSP, dependências, capabilities, código-fonte e build)
10. `node scripts/test-check-offline.js` (autoteste do verificador offline)
11. `node scripts/check-migrations.js` (congelamento de migrações)
12. `cargo fmt --all -- --check`
13. `cargo clippy --workspace --all-targets -- -D warnings`
14. `cargo test --workspace` (core + suíte de contrato SQLite + backup/restauração + contratos IPC)

Para rodar os testes E2E (Playwright):

```bash
pnpm exec playwright install chromium
pnpm test:e2e
```

## Instalação para Usuário Final (Windows)

1. Baixe o instalador principal **`Degrau_0.15.0_x64-setup.exe`** (ou o alternativo **`Degrau_0.15.0_x64_pt-BR.msi`**).
2. Execute o instalador e siga as telas em português. O instalador `.exe` (NSIS) instala apenas para o usuário atual (`%LOCALAPPDATA%\Degrau`), **sem exigir privilégios de administrador**, criando atalho no Menu Iniciar e opção de atalho na Área de Trabalho.
3. No Windows 10/11 atualizado, o Microsoft Edge WebView2 já vem instalado e nenhuma conexão com a internet é necessária. Em máquinas antigas sem WebView2, o bootstrapper embutido fará o download do runtime durante a instalação (veja [`ADR-0005`](docs/decisions/0005-backup-e-restauracao-por-arquivo.md) para gerar uma variante `offlineInstaller` sem rede durante a instalação).
4. **Atualizações e desinstalação**: instalar uma versão mais nova por cima preserva todos os alunos, histórico e folhas automaticamente. A desinstalação padrão **não apaga** seus dados em `%APPDATA%\com.degrau.desktop\`.

## Primeiro Uso e Impressão A4

Para o passo a passo completo voltado à família, consulte [`docs/guia-de-uso.md`](docs/guia-de-uso.md).

1. **Conferência inicial**: abra o Degrau, acesse **Configurações → Sobre** e confirme **`Canal: produção`** (versão `0.15.0`).
2. **Criar aluno e PIN**: cadastre o perfil do aluno na tela inicial; depois abra o **Painel dos Pais**, crie um PIN de 4–6 dígitos e **anote o código de recuperação de 12 caracteres** em local seguro. Se desejar, ajuste o **Ritmo de tempo** (`100%`, `125%`, `150%` ou `200%`).
3. **Nivelamento inicial (tela ou papel)**: comece pelo nivelamento das trilhas base (Soma, Subtração, Multiplicação, Divisão) para posicionar o aluno no degrau certo. As demais trilhas (Múltiplos e Divisores, Frações, Decimais, Porcentagem, Potências e Raízes — total de **9 trilhas / 97 etapas**) desbloqueiam automaticamente conforme o avanço ou podem ser liberadas manualmente no Painel dos Pais.
4. **Como imprimir limpo em A4, salvar PDFs e usar a "Folha de hoje"**:
   - Na tela inicial, cada cartão de trilha liberada exibe a sugestão diária (`Hoje: n folha(s) · ≈ X min`) e os botões **Folha de hoje** (reaproveitando folhas pendentes do dia na mesma etapa para evitar duplicatas), **PDF** (exportação direta em A4 sem cabeçalho do navegador e com nome automático, como `Soma_Nivel05_F-0012.pdf`, gabarito sempre separado) e **Mais opções → Gerar nova folha**.
   - Todas as folhas do aluno, gabaritos, lembretes e relatórios usam **A4 Retrato (`210 × 297 mm`, preto e branco)**: 20 questões por folha de treino (`2×10` em linha, `4×5` em contas armadas e chave de divisão); nivelamentos misturam contas em linha, armadas e na chave conforme a etapa; trilhas com exemplos oferecem também a **Folha de lembretes**.
   - No diálogo de impressão do Windows, use: **A4, Retrato, Escala 100%, Margens Nenhuma**, e desmarque **Cabeçalhos e rodapés** (em _Mais configurações_).
   - Na correção de folhas, o campo **Tempo total** fica no topo (obrigatório em treino e opcional em nivelamento) e divisões com resto oferecem campos separados `[quociente] r [resto]`; no nivelamento, **Parou aqui** marca todas as seguintes como não feitas e o **Resultado do nivelamento** mostra tabela por etapa, lista **Contas para rever** e resumo imprimível em 1 página A4.

## Backup e Restauração

Todos os dados do Degrau ficam salvos localmente em `%APPDATA%\com.degrau.desktop\degrau.db`.

### Como fazer backup

1. Na tela inicial do Degrau, clique no ícone de **Configurações** (engrenagem) no canto superior.
2. Na seção **Backup**, clique em **Fazer backup agora**.
3. Escolha onde salvar o arquivo (ex.: pendrive, pasta Documentos ou nuvem pessoal). O nome sugerido é `degrau-backup-AAAAMMDD-HHMMSS.db`.
4. Guarde o arquivo em local seguro: ele não é criptografado e contém os dados de estudo do aluno.

### Como restaurar um backup

1. Abra **Configurações** e, na seção **Restaurar**, clique em **Escolher backup…**.
2. Selecione o arquivo `.db`. O Degrau verifica a integridade do arquivo em modo somente leitura e exibe o resumo (quantidade de alunos, blocos, folhas, última atividade e tamanho).
3. Confira o resumo e clique em **Restaurar** na janela de confirmação. Os dados atuais serão substituídos, mas uma cópia de segurança automática (`degrau.db.pre-restore`) será mantida na pasta de dados.
4. O Degrau exibirá uma mensagem e será fechado automaticamente. **Abra o Degrau novamente** para concluir a restauração e ver a confirmação na tela inicial.

> **Atenção sobre o PIN em backups e migrações:** o hash do PIN do Painel dos Pais, o ritmo por aluno e as trilhas liberadas ficam armazenados no banco (`setting`). Ao exportar um backup, essas preferências vão junto; ao restaurar um backup, os valores atuais são substituídos pelos do arquivo. Backups da versão `0.9.0` (esquema 3) são restaurados e migrados automaticamente para o esquema 4 no boot (com cópia de segurança automática `<db>.pre-migration-v3` antes de migrar); versões anteriores (`0.9.0`) recusam backups de esquema mais novo (`newer_than_app`).

## Painel dos Pais

O **Painel dos Pais** (acessível pelo botão discreto na tela inicial) concentra o acompanhamento de progresso por trilha (incluindo o link **Ver nivelamento**), atividade diária, sequências, pontos de atenção (tags e contas mais erradas), histórico paginado com detalhe por bloco e relatório imprimível em A4.

- **PIN e código de recuperação**: no primeiro acesso, crie um PIN de 4 a 6 dígitos numéricos. O Degrau gera um **código de recuperação de 12 caracteres** exibido **uma única vez** — anote-o e guarde-o em local seguro. Caso esqueça o PIN, use **Esqueci o PIN** para definir um novo PIN com esse código (um novo código é gerado a cada troca ou redefinição).
- **Proteção de ações destrutivas**: quando o PIN está configurado, **Arquivar aluno** e **Restaurar backup** também solicitam o PIN em um diálogo antes de prosseguir. Exportar backup, criar/trocar aluno e todas as atividades de treino continuam livres.
- **Ritmo de tempo e folhas por dia**: no painel, os pais podem escolher o **Ritmo de tempo** (`100%`, `125%`, `150%` ou `200%`), definir de **1 a 6 blocos por dia** e escolher, por operação, **Automático** ou de **0 a 5 folhas por dia** (persistidos em `setting` e preservados no backup; veja [`ADR-0019`](docs/decisions/0019-plano-folhas-do-dia.md)).
- **Diagnóstico para suporte**: em **Configurações → Sobre**, o botão **Copiar informações para suporte** copia apenas versão do app/esquema/sistema, contagens agregadas, data do último backup e pasta de logs — sem nomes de alunos, respostas, PIN ou tokens.
- **Bloqueio progressivo e inatividade**: após 5 tentativas incorretas seguidas, o acesso é bloqueado progressivamente (1 min → 5 min → 15 min → 60 min), persistido mesmo se o programa for fechado. A sessão do painel expira automaticamente após 10 minutos sem uso.
- **Modelo de ameaça ([`ADR-0007`](docs/decisions/0007-hash-pin-argon2id-e-modelo-de-ameaca.md))**: o PIN impede que uma criança abra o painel pela interface, mas **não criptografa os dados em repouso** — o arquivo `degrau.db` e os backups `.db` permanecem em SQLite padrão sem criptografia.

## Build de Produção e Instalador Windows

O **único** caminho oficial para gerar instaladores Windows de produção (`DEGRAU_CHANNEL=prod`) é:

```bash
pnpm build:installer
```

Os instaladores Windows (`Degrau_0.15.0_x64-setup.exe` e `Degrau_0.15.0_x64_pt-BR.msi`) são gerados em `target/release/bundle/`. Binários compilados sem `pnpm build:installer` (por exemplo `pnpm tauri build --no-bundle`) rodam sempre no canal de teste (`com.degrau.desktop.dev`), nunca no diretório real.

No instalador oficial em execução no Windows (`Canal: produção`), o banco SQLite (`degrau.db`) e os logs diários (`logs/degrau.log.YYYY-MM-DD`) ficam salvos em `%APPDATA%\com.degrau.desktop\`.

## Documentação e Teste Real

- [`docs/guia-de-uso.md`](docs/guia-de-uso.md) — guia rápido de uso para a família
- [`docs/teste-real.md`](docs/teste-real.md) — roteiro de 14 dias de uso real com o aluno (`0.15.0`)
- [`docs/feedback-teste-real.md`](docs/feedback-teste-real.md) — modelo de registro de observações e feedback
- [`#instalação-para-usuário-final-windows`](#instalação-para-usuário-final-windows) — guia de instalação no Windows (`0.15.0`)
- [`AGENTS.md`](AGENTS.md) — regras permanentes de engenharia
- [`docs/00-visao.md`](docs/00-visao.md) a [`docs/05-roadmap.md`](docs/05-roadmap.md) — visão, arquitetura, dados, regras de negócio, design system e roadmap
- [`docs/decisions/`](docs/decisions/) — ADRs (`0001` a `0019`)
- [`docs/relatorios/`](docs/relatorios/) — relatórios por fase e release (`0.15.0`)
