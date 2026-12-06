# ADR-0009: Migração 0004 (Catálogo de Trilhas Aberto) e Cópia Automática Pré-Migração

- **Status:** Aceito
- **Data:** 2026-12-05
- **Fase:** Fase 9 — Fundação para Novas Trilhas + Múltiplos e Divisores

## Contexto

As migrações congeladas `0002_progress_and_blocks.sql` e `0003_worksheets.sql` definem `CHECK (track IN ('addition', 'subtraction', 'multiplication', 'division'))` em `student_progress`, `block_result` e `worksheet`. No SQLite, uma constraint `CHECK` não pode ser alterada por `ALTER TABLE`; sem removê-la, gravar `track = 'factors'` (ou qualquer trilha das Fases 10–12) falha com `SQLITE_CONSTRAINT_CHECK (275)`.

## Auditoria Completa dos `CHECK` nas Migrações `0001` a `0003`

| Tabela | Coluna | Constraint atual (`0001`–`0003`) | Ação na `0004` |
| :--- | :--- | :--- | :--- |
| `student` | `active` | `CHECK (active IN (0, 1))` | **Mantida** |
| `student_progress` | `track` | `CHECK (track IN ('addition', 'subtraction', 'multiplication', 'division'))` | **Alterada** para `CHECK (length(trim(track)) > 0)` |
| `student_progress` | `consecutive_approvals`, `time_goal_tightened`, `placed_by_placement` | `>= 0`, `IN (0, 1)` | **Mantidas** |
| `session` | `origin` | `CHECK (origin IN ('screen', 'paper', 'mixed'))` | **Mantida** |
| `block_result` | `track` | `CHECK (track IN ('addition', 'subtraction', 'multiplication', 'division'))` | **Alterada** para `CHECK (length(trim(track)) > 0)` |
| `block_result` | `origin`, `outcome`, `question_count`, `correct_count`, `total_seconds`, `avg_seconds_per_question`, `engine_version` | Domínios fechados e invariantes numéricas | **Mantidas** |
| `attempt` | `origin`, `position`, `is_correct`, `elapsed_ms` | Domínios fechados e invariantes numéricas | **Mantidas** |
| `worksheet` | `track` | `CHECK (track IN ('addition', 'subtraction', 'multiplication', 'division'))` | **Alterada** para `CHECK (length(trim(track)) > 0)` |
| `worksheet` | `kind`, `status`, `question_count`, `engine_version`, `printed_count`, `total_seconds` | Domínios fechados e invariantes numéricas | **Mantidas** |

Somente a coluna `track` muda nas 3 tabelas; a validação de trilhas válidas passa a ser responsabilidade exclusiva do catálogo do `core` (`levels::track_catalog()`). `track_unlock` e `intro_seen` permanecem em `setting`.

## Decisão 1: Reconstrução Segura em `0004_open_track_catalog.sql`

- As migrações `0001` a `0003` permanecem intactas (congeladas).
- **Comportamento verificado do migrador (`sqlx-sqlite 0.8.6`)**: em `sqlx-sqlite-0.8.6/src/migrate.rs` (`Migrate::apply`), o driver ignora `-- no-transaction` e envolve incondicionalmente cada migração em `self.begin()` / `tx.commit()`. Como no SQLite `PRAGMA foreign_keys` é um no-op dentro de transação, `run_migrations` (`crates/store-sqlite/src/lib.rs`) adquire uma única conexão dedicada do pool, alterna `PRAGMA foreign_keys = OFF` **fora** da transação, executa `EMBEDDED_MIGRATOR.run_direct(&mut *conn)`, restaura incondicionalmente `PRAGMA foreign_keys = ON` na mesma conexão e executa `PRAGMA foreign_key_check` (abortando o boot se houver qualquer violação).
- Passos exatos executados na `0004` (dentro da transação atômica do `sqlx-sqlite`):
  1. Para cada tabela (`student_progress`, `block_result`, `worksheet`): criar `<table>_new` com `CHECK (length(trim(track)) > 0)`, copiar 100% das linhas via `INSERT INTO <table>_new (...) SELECT ... FROM <table>`, executar `DROP TABLE <table>` **antes** do rename, executar `ALTER TABLE <table>_new RENAME TO <table>` e recriar exatamente todos os índices originais (incluindo os índices únicos parciais `WHERE deleted_at IS NULL`).
     - **Por que `DROP` antes de `RENAME`**: a partir do SQLite 3.26, renomear uma tabela pai (`block_result` -> `block_result_old`) reescreveria automaticamente a FK de `attempt(block_result_id)` para a tabela antiga. Fazendo `DROP TABLE block_result` antes de `ALTER TABLE block_result_new RENAME TO block_result`, a referência `REFERENCES block_result(id)` na tabela `attempt` permanece intacta e imposta.
  2. Ao término da transação, `run_migrations` restaura `PRAGMA foreign_keys = ON` na conexão e executa `PRAGMA foreign_key_check`.
- `CURRENT_MAX_MIGRATION` avança de `3` para `4`. Backups do esquema `3` continuam aceitos e migrados automaticamente no boot; versões antigas (máximo `3`) recusam backups do esquema `4` com `newer_than_app`.

## Decisão 2: Cópia Automática Pré-Migração (Recurso Permanente)

- No boot (`init_db`), antes de aplicar migrações em um banco existente em disco cuja versão aplicada em `_sqlx_migrations` seja `< CURRENT_MAX_MIGRATION`, o Degrau faz `PRAGMA wal_checkpoint(TRUNCATE)` e gera uma cópia consistente via `VACUUM INTO` em `<db>.pre-migration-v<N>` (escrita em temporário + rename atômico), mantendo apenas a mais recente por versão de origem `N`.
- Se a cópia pré-migração falhar, o boot é abortado com erro explícito (exibido pelo diálogo calmo já aprovado via `tauri-plugin-dialog`) e log sem dados da criança, sem aplicar nenhuma migração sobre o banco original.

## Consequências

- Fases futuras (10, 11, 12+) podem adicionar novas trilhas no catálogo do `core` sem reconstruir tabelas.
- Atualizações reais do usuário (`0.9.0 → 0.10.0` e futuras) passam a ter rede de segurança automática (`degrau.db.pre-migration-v3`) antes de qualquer alteração de esquema.
