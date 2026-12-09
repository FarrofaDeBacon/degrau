# 05 - Roadmap de Evolução: Degrau

Fases oficiais definidas pela Direção do Projeto. Cada fase = uma branch = um PR = um relatório (`docs/relatorios/fase-<N>.md`) = uma tag.

---

### Fase 0 — Fundação (Escopo Atual)
- Scaffold: Tauri 2 + SvelteKit static + TypeScript strict + Tailwind 4 + Cargo workspace (`crates/core`, `crates/store-sqlite`, `src-tauri`).
- Governança: `AGENTS.md`, `docs/` (00 a 05), ADRs 0001 a 0003, relatórios (README + TEMPLATE).
- Design system base: tokens OKLCH, tema claro/escuro, componentes base.
- App shell simples e i18n pt-BR.
- Logs em arquivo com rotação diária, instância única, diálogo nativo de erro no boot.
- SQLite com migração `0001_init.sql` e suíte de contrato inicial.
- Qualidade: `pnpm verify` (`scripts/verify.js`), hook pre-push, scripts `check-no-hardcoded-colors.js`, `check-no-mocks-in-build.js`, `check-migrations.js`, CI em Ubuntu e Windows.
- Aceite: `pnpm tauri dev` abre a janela; `pnpm verify` 100% verde; `pnpm tauri build` gera instalador Windows; CI verde.

### Fase 1 — Motor de Exercícios
- PRNG determinístico próprio; `generate_block(stage_id, seed, n)` em `crates/core/src/engine`.
- Geradores de todas as etapas das trilhas A a D (`docs/03-regras-negocio.md`).
- Testes por etapa: resposta correta, faixa de números, restrições ("vai um", "empresta", sem negativos), sem repetição, determinismo.
- Aceite: todas as etapas cobertas por testes; nenhuma dependência nova.

### Fase 2 — Níveis e Progressão
- `levels/` (etapas, metas de tempo, pisos), `progress/` (aprovação, retrocesso, repetição, aperto de meta), nivelamento (adaptativo e fixo).
- Aceite: funções puras com testes de cenário (aprovação, repetição, retrocesso, aperto de meta, nivelamento).

### Fase 3 — Banco Local e Modo Tela
- Migrações `0002`, stores SQLite, suíte de contrato; comandos `start_block` e `submit_block` (transação única).
- Tela de bloco (1 questão por tela, teclado físico e na tela, Enter confirma) e tela de resultado.
- Aceite: bloco completo grava `block_result` e `attempt` e atualiza o progresso; dados persistem após reabrir; e2e do fluxo.

### Fase 4 — Alunos e Sessão Diária
- Cadastro de aluno, nivelamento na tela, home "Sessão de hoje" (2 a 3 blocos, ~15 min), streak, mensagens positivas.
- Aceite: aluno novo -> nivelamento -> sessão diária -> progresso persistido; e2e.

### Fase 5 — Modo Papel (Impressão e Correção)
- Migração `0003_worksheets.sql`; geração de 1 a 5 folhas; gabarito separado; folha de nivelamento fixa.
- Impressão A4 P&B via `window.print` (ADR-0003); reimpressão idêntica pelo ID.
- Tela de correção (modo rápido e modo marcação) com tempo total; mesma regra de aprovação.
- Aceite: gerar -> imprimir -> corrigir -> progresso atualizado; folha do aluno nunca mostra respostas; legível em P&B; e2e.

### Fase 6 — Instalador, Backup e Offline
- Instalador Windows testado em máquina limpa; ícone e atalho.
- Backup e restauração do banco por arquivo (ADR próprio definindo mecanismo e capabilities mínimas).
- Verificação automatizada de ausência de requisições de rede.
- Aceite: instala, roda sem internet, backup restaura em outra instalação.

### Fase 7 — Painel dos Pais
- Acesso por PIN (Argon2id + bloqueio progressivo); progresso por trilha, tempo por dia, streak, erros mais comuns, histórico por origem; relatório imprimível.
- Aceite: dados vêm dos attempts; nada sai do computador; e2e.

### Fase 8 — Preparação para o Uso Real (Concluída — `0.9.0`)
- Proteção de ações destrutivas por PIN, ritmo por aluno (`100%`, `125%`, `150%`, `200%`), diagnóstico para suporte sem dados pessoais e pacote de teste real de 14 dias.

### Fase 9 — Fundação para Novas Trilhas + Múltiplos e Divisores (Concluída — `0.10.0`)
- Catálogo único de trilhas (`levels::track_catalog()`), migração `0004_open_track_catalog.sql` com cópia automática pré-migração, pré-requisitos e liberação manual pelos pais, layout `equation | blank`, cartão de exemplo resolvido (`StageIntroCard` e caixa P&B na folha A4), isolamento de dados de desenvolvimento (`DEGRAU_DATA_DIR`, ADR-0010) e nova trilha `factors` (8 etapas de múltiplos, MMC e MDC).

### Fase 10 — Frações (Concluída — `0.11.0`)
- Novos formatos de resposta (`fraction` e `mixed`), forma canônica (`canonical`), verificação detalhada (`NotSimplified` / `WrongFormat`) com tag `not_simplified`, motor `ENGINE_VERSION = 3`, trilha `fractions` (16 etapas), componente `FractionText` para exibição empilhada em tela e papel A4, entrada com prévia ao vivo e teclas `/` e espaço no teclado na tela.

### Fase 11 — Decimais (Concluída — `0.12.0`)
- Novo formato de resposta `decimal` (`Answer::Decimal { units, scale }` em aritmética inteira exata, `canonical_decimal`, notação brasileira com vírgula), motor `ENGINE_VERSION = 4`, trilha `decimals` (16 etapas com pré-requisitos `addition >= 07`, `subtraction >= 07`, `multiplication >= 06`, `division >= 03`), tecla `","` exclusiva para `decimal` no `NumericKeypad`, 16 exemplos resolvidos e 5 etiquetas no Painel dos Pais (`decimal_fraction`, `decimal_add`, `decimal_shift`, `decimal_mul`, `decimal_div`).

### Fase 12 — Porcentagem (Concluída — `0.13.0`)
- Trilha `percent` (15 etapas, catálogo com 8 trilhas / 85 etapas), motor `ENGINE_VERSION = 5`, notação 100% simbólica (`"35%"`, `"p% × n"`, `"n + p%"`, `"n − p%"`, `"a/b = __%"`, `"p% × __ = r"`), reuso integral dos formatos existentes (`integer`, `decimal`, `fraction`) sem formato novo nem componente novo, pré-requisitos (`decimals >= 03`, `fractions >= 03`, `multiplication >= 06`, `division >= 03`), 15 exemplos resolvidos e 5 etiquetas no Painel dos Pais (`percent_convert`, `percent_of`, `percent_rate`, `percent_change`, `percent_inverse`).

### Fase 13 — Potências e Raízes (Concluída — `0.14.0`, `v0.14.0-fase13`)
- Trilha `powers` (12 etapas, catálogo com 9 trilhas / 97 etapas), motor `ENGINE_VERSION = 6`, todas com resposta inteira positiva (`integer`), notação simbólica (`"n^k"`, `"√n"`, `"√(expressão)"`) renderizada com expoente sobrescrito (`<sup>` sem alterar altura de linha na folha A4) e glifo `√` (`U+221A`) embutido localmente (`DegrauMath`), `aria-label` natural em pt-BR, pré-requisitos (`multiplication >= 06`, `division >= 03`), 12 exemplos resolvidos e 4 etiquetas no Painel dos Pais (`power`, `root`, `order_ops`, `pythagoras`).

### Fases 14 a 16 + Integridade de Backup — Release `0.15.0` (Concluídas)
- **Fase 14 (PR #17):** impressão A4 retrato (`210 × 297 mm`, ADR-0015), cabeçalho estilo Kumon com tempo-alvo ajustado pelo Ritmo e caixa de acertos, alinhamento `subgrid`, algarismos uniformes em frações, caixas de lacuna `>= 12 × 8 mm`, botão `"Parou aqui"` na correção do nivelamento e sonda real no WebView2.
- **Fase 15 (PR #18):** contas armadas (`4×5`, 19 etapas, inclusive multiplicação `2×2` com `>= 28 mm` livres e decimais com vírgula alinhada), divisão na chave no padrão brasileiro (`4×5`, 4 etapas, caixa `"resto"` em `division.03` e `05`) e nivelamentos com estilos mistos (`planMixedPrintPages`, ADR-0016).
- **Fase 16 (PR #19):** folha de lembretes A4 retrato P&B (1–2 páginas, nas 5 trilhas com exemplos, acessível em *Ponto de partida* e *Gerar folhas*).
- **Correção de integridade (`fix/backup-sigbus`, PR #20):** `close_db_pool` determinístico + `RunEvent::Exit`, conexão direta sem pool em `inspect_sqlite_backup`, consolidação WAL via `VACUUM INTO` em `apply_pending_restore` e teste de compatibilidade com fixture binária sintética v4 (comprovado `200/200` no Ubuntu CI).

### Fases Planejadas (pós-`0.15.0`)
- Potências de frações e decimais, números inteiros negativos, expressões numéricas gerais, equações simples e problemas com texto.

---

### Fora do Escopo Atual
Sincronização entre aparelhos e versão celular.
