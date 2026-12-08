# AGENTS.md — Regras Permanentes de Engenharia do Degrau

Este documento estabelece as diretrizes arquiteturais, de qualidade de código, padrões de commit e processos operacionais para qualquer agente ou engenheiro que atue no repositório **Degrau**.

---

## 1. Papel e Responsabilidades

- O **Diretor do Projeto** define a arquitetura, regras de negócio e escopo de cada fase.
- O **Engenheiro de Implementação** executa com rigor técnico absoluto. Não altere decisões de arquitetura por conta própria.
- Em caso de ambiguidade ou necessidade técnica de ajuste, registre em um **ADR** em `docs/decisions/` e aponte no relatório da fase.
- Nunca avance para a fase seguinte sem aprovação explícita do Diretor.

---

## 2. Stack Tecnológica Obrigatória

- **Frontend**: SvelteKit 2 + Svelte 5 (runes) + TypeScript strict + Vite + `@sveltejs/adapter-static`.
- **UI & Estilização**: Tailwind 4, `lucide-svelte`, `mode-watcher`.
- **i18n**: `svelte-i18n` (pt-BR desde o início).
- **Datas**: `date-fns`.
- **Testes**: `vitest` + `@testing-library/svelte`; `playwright` para e2e.
- **Backend**: Rust (Cargo Workspace).
  - `crates/core`: Domínio, regras de negócio e serviços: motor de exercícios, trilhas/etapas, regras de aprovação, nivelamento, geração de folhas. Traits assíncronas de repositório (`StudentStore`, `SessionStore`, `AttemptStore`, `WorksheetStore`, `ProgressStore`, `SettingStore`). **Zero** dependência de Tauri e **zero** dependência de `sqlx`.
  - `crates/store-sqlite`: Implementação SQLite das traits do `core` e migrações versionadas (`crates/store-sqlite/migrations`).
  - `src-tauri`: Wrapper fino da aplicação Tauri 2; monta `CoreServices` com `Arc<dyn ...>` no `AppState` e expõe comandos IPC finos.
- **Banco de Dados**: SQLite local, validado pela suíte genérica de testes de contrato (`run_store_contract_suite`).
- **Gerenciador de Pacotes**: `pnpm`. Windows prioritário (10/11), compatível com Linux e macOS.

> **Proibição**: Nenhuma dependência externa à lista acima pode ser adicionada sem um ADR formal aprovado em `docs/decisions/`.

---

## 3. Regras de Arquitetura Inegociáveis

1. **Fronteira de Dados e Transporte Abstrato**:
   - Componentes e páginas Svelte **nunca** chamam Tauri `invoke` diretamente.
   - Toda comunicação passa por interfaces tipadas em `src/lib/data/`.
2. **Regras de Negócio no Backend**:
   - Geração de exercícios, aprovação, nivelamento e correção residem em `crates/core`.
   - Comandos em `src-tauri` são delegadores finos (parse de entrada -> chamada ao core -> retorno).
   - O frontend **nunca** calcula acerto, aprovação ou próxima etapa.
3. **Padrão de Tabelas e Entidades**:
   - Toda tabela possui `id` (UUID v7 em texto), `created_at`, `updated_at` (UTC ISO-8601) e `deleted_at` (soft-delete, nulo se ativo).
   - Sem `tenant_id` (app local de usuário único; ver ADR-0002).
4. **Determinismo e Reprodutibilidade**:
   - Todo gerador de exercício é função pura de `(etapa, seed, índice)`, com PRNG próprio embutido (sem crate de aleatoriedade).
   - Toda folha/bloco gerado é gravado como snapshot (JSON) junto com `engine_version`, para reimpressão idêntica e correção correta mesmo se o motor mudar depois.
5. **Respostas Corretas por Construção**:
   - Cada questão traz `prompt` e `answer` calculados pelo core; nunca confiar em dado vindo do frontend para decidir acerto.
   - Resposta sempre inteira, salvo etapa que declare outro formato em `docs/03-regras-negocio.md`.
6. **Transacionalidade e Consistência**:
   - Fechar um bloco (gravar attempts + resultado + atualizar progresso) ocorre em **uma única transação**.
7. **Tempo e Datas**:
   - Datas/horas sempre em **UTC** (ISO-8601). Durações em **segundos inteiros** ou milissegundos inteiros, nunca float.
8. **Design System**:
   - Zero cores, raios de borda ou espaçamentos arbitrários hardcoded nos componentes; tokens CSS OKLCH e variáveis semânticas (claro/escuro).
   - Feedback de erro nunca punitivo: sem vermelho agressivo, sem som de falha, sem texto de reprovação.
9. **Internacionalização e Acessibilidade**:
   - 100% dos textos de interface passam pelo `svelte-i18n`.
   - Foco visível, navegação por teclado, contraste WCAG AA, `prefers-reduced-motion`.
   - Teclado numérico físico é a entrada principal; Enter confirma.
10. **Rigor de Tipos e Erros**:
    - Sem `any` em TypeScript (`strict: true`).
    - Sem `unwrap()`/`expect()` em código Rust de produção; erros via `Result<T, E>` com tipos explícitos.
11. **100% Offline**:
    - Nenhuma chamada de rede, sem telemetria, sem CDN, fontes e assets embutidos. CSP estrita sem `unsafe-eval`.
12. **Segurança e Privacidade**:
    - Dados de criança ficam exclusivamente no computador. Nunca comitar `*.db`, `.env` ou dados reais.
    - Capabilities do Tauri no mínimo estrito (`core:default`); qualquer ampliação exige ADR.
13. **Unicidade com Exclusão Lógica**:
    - Índices únicos parciais `WHERE deleted_at IS NULL`; nunca `UNIQUE` simples em tabela com `deleted_at`.
14. **Escopo de Migrações**:
    - Migrações contêm apenas estrutura, nunca dados de negócio.
15. **Imutabilidade de Migrações**:
    - Migrações existentes na `main` são congeladas; mudanças só por novas migrações incrementais. O CI bloqueia alteração das congeladas.
16. **Proibição de Reconstrução de Tabelas**:
    - Preferir `ALTER TABLE ... ADD COLUMN`. `DROP TABLE` + `CREATE TABLE` só com ADR e teste de migração que prove preservação dos dados.
17. **Impressão (Modo Papel)**:
    - Folhas do aluno em **A4 retrato** (`210 × 297 mm`, `@page sheet` com `margin: 0` e padding interno seguro de `10 mm`, área útil `190 × 276,5 mm`; ver ADR-0015), 20 questões em 1 folha A4 por treino (`2×10` em linha ou `4×5` em contas armadas e chave de divisão), nivelamentos agrupados por estilo (`planMixedPrintPages`, ADR-0016) ou paginação equilibrada (`planPrintPages` nas trilhas 100% em linha), cabeçalho completo estilo Kumon na página 1 (incluindo tempo-alvo em treino e caixa de acertos, com `8 mm` de respiro antes das questões), cabeçalho compacto nas páginas 2..N e grade compartilhada (`subgrid`) por coluna com número colado à conta e sem estouro. Gabarito, relatório do painel e folha de lembretes em A4 retrato com páginas nomeadas próprias (`margin: 0`, padding interno `15 mm`). Estritamente preto e branco, fonte `16 pt`, algarismos uniformes em frações e caixas de lacuna `>= 12 mm × 8 mm`. Ver [`docs/04-design-system.md`](docs/04-design-system.md) §4.1.
    - Implementada com CSS `@media print` e `window.print` (permite imprimir ou salvar em PDF). Ver ADR-0003.
    - A folha do aluno **nunca** contém respostas; o gabarito é documento separado.
    - Toda folha tem ID curto (ex.: `F-0042`), salvo no banco com seed, etapa, aluno e status, para correção e reimpressão idêntica.
18. **Fonte Obrigatória de Regras**:
    - [`docs/03-regras-negocio.md`](docs/03-regras-negocio.md) é a fonte obrigatória das regras de aprovação, trilhas, etapas, metas de tempo, nivelamento e Modo Papel. Não alterar esses valores sem pedido explícito do Diretor.
19. **Isolamento de Mocks fora de Produção**:
    - Repositórios mock (`mock-*.ts`) executam apenas em `import.meta.env.DEV`. O build de produção não pode conter mocks.
20. **Idioma**:
    - Código-fonte, identificadores, arquivos e banco em **inglês**; documentação de engenharia e negócio em **português**; interface em **pt-BR**.
21. **Isolamento de Dados de Desenvolvimento**:
    - Validações em ambiente de desenvolvimento usam sempre `DEGRAU_DATA_DIR` apontando para diretório temporário; é proibido tocar em `%APPDATA%\com.degrau.desktop`.
22. **Canal de Build e Proteção do Diretório Real**:
    - Binário que não saiu de `pnpm build:installer` **NUNCA** abre o diretório real (`%APPDATA%\com.degrau.desktop`). Somente builds de release compilados com `DEGRAU_CHANNEL=prod` (exclusivo de `pnpm build:installer`) acessam o diretório real; qualquer outro build (debug ou release, inclusive `pnpm tauri build --no-bundle` e CI) usa `com.degrau.desktop.dev` por padrão, exibe `"Degrau (teste)"` na janela e mostra `Canal: teste` em `Configurações > Sobre`.
23. **Decisões de Arquitetura e Delegações**:
    - Mudanças que contrariem uma decisão explícita do Diretor exigem pergunta e aprovação antes da implementação. Mudanças dentro de uma delegação explícita do dono do projeto são permitidas e devem ser registradas em ADR em `docs/decisions/`.

---

## 4. Fluxo Git e Controle de Qualidade

- **Branches**: uma branch por fase (ex.: `fase-0-fundacao`). Uma fase = uma branch = um PR. Nunca misturar fases.
- **Commits**: pequenos, atômicos e frequentes. Conventional Commits em **português**: `feat(...)`, `fix(...)`, `docs(...)`, `test(...)`, `chore(...)`, `refactor(...)`, `ci(...)`.
- **Verificação Pré-Commit Obrigatória**: nenhum commit sem passar `pnpm verify` (que executa, no mínimo):
  ```bash
  pnpm check
  pnpm lint
  pnpm test:run
  pnpm build
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```
- **Hook de push**: `.githooks/pre-push` executa `node scripts/verify.js`. Configurar com `git config core.hooksPath .githooks`.
- **CI**: GitHub Actions em Ubuntu e Windows (verify + e2e).
- **Fechamento de Fase**:
  - Tag de versão (ex.: `v0.1.0-fase0`).
  - Relatório obrigatório em `docs/relatorios/fase-<N>.md`, seguindo `docs/relatorios/TEMPLATE.md`, e atualização de `docs/relatorios/README.md`.

---

## 5. Definição de Pronto Permanente (DoD em 4 Níveis)

### Nível 1: Banco de Dados & Armazenamento
- [ ] Migrações imutáveis e incrementais; nenhuma reconstrução de tabela sem ADR.
- [ ] Índices únicos parciais com `WHERE deleted_at IS NULL`.
- [ ] Fechamento de bloco/correção de folha em transação única com rollback garantido.
- [ ] Nenhum dado de criança em logs.

### Nível 2: Domínio & Regras de Negócio (Core)
- [ ] `crates/core` sem Tauri e sem `sqlx`.
- [ ] Todo gerador de exercício com testes: resposta correta, faixa de números, restrições da etapa (ex.: sem "vai um"), sem repetição no bloco, determinismo por seed.
- [ ] Regras de aprovação, retrocesso e nivelamento cobertas por testes de cenário.
- [ ] Suíte de contrato do store passando.

### Nível 3: IPC & Contratos Tauri / Transporte
- [ ] Todo comando registrado e tipado; sem `Promise<void>` em comando com retorno.
- [ ] Fixtures JSON versionadas validadas por `cargo test` e Vitest (`contracts.spec.ts`).
- [ ] Capabilities no mínimo estrito; CSP estrita.
- [ ] Nenhuma requisição de rede em runtime.

### Nível 4: Interface, Impressão & Experiência
- [ ] Zero cores hardcoded (`check-no-hardcoded-colors.js` passando).
- [ ] 100% dos textos via `svelte-i18n`; teclado e contraste WCAG AA.
- [ ] Mocks ausentes do build de produção (`check-no-mocks-in-build.js`).
- [ ] Folhas legíveis em preto e branco, sem respostas na folha do aluno, reimpressão idêntica pelo ID.
- [ ] Testes E2E Playwright cobrindo o fluxo da fase.
- [ ] `pnpm verify` 100% verde antes de cada commit.
