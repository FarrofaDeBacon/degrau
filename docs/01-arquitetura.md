# 01 - Arquitetura de Software: Degrau

## 1. Visão Geral

Aplicação desktop local (Tauri 2) com frontend estático (SvelteKit) e backend Rust em workspace. Todas as regras (exercícios, aprovação, nivelamento, folhas) vivem em `crates/core`, independente de banco e de interface.

```
+-------------------------------------------------------------+
|                         FRONTEND                            |
|   SvelteKit 2 + Svelte 5 (Runes) + Tailwind 4 (Static SPA)  |
|                                                             |
|   Rotas / Páginas  --->  src/lib/data (Ports tipados)       |
|                              |                              |
|                   src/lib/data/tauri-*.ts (invoke)          |
+------------------------------|------------------------------+
                               | IPC Tauri
+------------------------------v------------------------------+
|                      BACKEND (RUST)                         |
|  [src-tauri]  Wrapper fino: AppState + comandos IPC         |
|  [crates/core]  Domínio, serviços, traits de store          |
|     engine (geradores) | levels | progress | worksheet       |
|  [crates/store-sqlite]  SQLite + migrations                 |
+-------------------------------------------------------------+
```

## 2. Camadas do Frontend

1. **Rotas (`src/routes`)**: Svelte 5 com runes. Nenhuma rota chama IPC ou SQLite diretamente.
2. **Acesso a Dados (`src/lib/data`)**: interfaces TypeScript estritas (`StudentRepository`, `BlockRepository`, `WorksheetRepository`, `ProgressRepository`). Implementação Tauri em produção; mocks em memória só em `DEV`.
3. **UI e Tokens (`src/lib/ui`, `src/lib/theme`)**: tokens CSS OKLCH, claro/escuro.
4. **Impressão (`src/lib/print`)**: componentes de folha, gabarito e relatório com CSS `@media print` (A4, P&B).

## 3. Camadas do Backend

1. **`crates/core`**
   - `engine/`: geradores por etapa, PRNG determinístico próprio, `generate_block(stage_id, seed, n)`.
   - `levels/`: definição de trilhas e etapas (dados), metas de tempo.
   - `progress/`: aprovação, retrocesso, repetição, nivelamento (funções puras).
   - `worksheet/`: montagem de folha, gabarito, ID curto, snapshot.
   - `services/`: orquestra regras + stores em transação.
2. **`crates/store-sqlite`**: SQLite (`sqlx`), WAL, `foreign_keys = ON`, migrações versionadas.
3. **`src-tauri`**: config, logs em arquivo (rotação diária), instância única, comandos finos.

## 4. Fluxos Principais

- **Bloco na tela**: `start_block` (core gera e devolve questões) -> aluno responde -> `submit_block` (core corrige, grava attempts + resultado + progresso em uma transação) -> UI mostra resultado.
- **Folha em papel**: `create_worksheets` (gera, grava snapshot, devolve para impressão) -> imprimir folha e gabarito -> `grade_worksheet` (digitação de respostas ou marcação ✓/✗ + tempo total) -> mesma regra de aprovação.
- **Backup por arquivo**: `export_backup` (diálogo nativo no Rust, caminho nunca enviado ao frontend) -> `BackupStore::backup_to` (`VACUUM INTO` em `.tmp` ao lado do destino + rename atômico) -> grava `last_backup_at` e `audit_log` somente após sucesso.
- **Restauração em duas etapas**: `pick_backup_to_restore` (diálogo nativo no Rust + inspeção somente leitura em `store-sqlite` + token efêmero de uso único em memória) -> UI exibe `BackupInfo` e pede confirmação explícita -> `restore_backup(token)` (revalida, copia para `<db>.restore-pending`, UI mostra aviso de fechamento, app executa `exit(0)`) -> próximo boot executa `apply_pending_restore` **antes** de abrir o pool (salva `<db>.pre-restore`, remove `-wal`/`-shm`, move pending, abre e migra, grava `last_restore_at` e `restore_outcome_pending_notice`).
