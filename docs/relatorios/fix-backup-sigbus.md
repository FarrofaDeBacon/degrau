# Relatório de Correção — `SIGBUS` e Integridade de `.pre-restore` no Backup/Restauração (`fix/backup-sigbus`)

- **Branch / PR:** `fix/backup-sigbus` (a partir da `main` pós-PR #19) — [PR #20](https://github.com/FarrofaDeBacon/degrau/pull/20)
- **Versão:** `0.14.0` (sem bump, sem migração nova, sem dependência nova)
- **Classificação:** Correção de **integridade de dados em código de produção** (`crates/store-sqlite` + `src-tauri`) + testes de regressão e compatibilidade v4

## Causa Raiz e Mudança em Produção (Resumo)

1. **Onde ocorria:** em `pool.close().await` (antes de `apply_pending_restore` / cópia `.pre-restore`) e em `inspect_sqlite_backup_with_max_version`, sobre o par `degrau.db-shm` (mapeado via `mmap`) e `degrau.db-wal` abertos pela worker thread do `sqlx-sqlite`.
2. **Por que gerava `SIGBUS` e `.pre-restore` corrompido:** no `sqlx 0.8.6`, uma corrida entre `PoolInner::close()` e `PoolConnection::drop -> return_to_pool()` fazia `pool.close().await` retornar com `size > 0` e a worker thread ainda executando `sqlite3_close()` (checkpoint WAL + leitura/escrita em `-shm`). No Linux, sobrescrever/truncar `-shm` (`O_TRUNC`) com o `mmap` ainda ativo dispara `SIGBUS` (sinal 7); renomear `degrau.db` para `.pre-restore` e apagar `-wal` antes do checkpoint corrompe `.pre-restore` (e em produção `src-tauri` tampouco fechava o pool em `RunEvent::Exit`).
3. **O que mudou em produção:** (a) `close_db_pool` executa `PRAGMA wal_checkpoint(TRUNCATE)` e drena `pool.close().await` até `pool.size() == 0`, agora chamado também em `tauri::RunEvent::Exit`; (b) `inspect_sqlite_backup_with_max_version` usa conexão direta (`SqliteConnection` + `conn.close().await`, `mmap_size = 0`, `immutable` quando sem `-wal`), sem pool; (c) `apply_pending_restore` consolida `degrau.db + -wal` via `VACUUM INTO` em `.pre-restore` sempre que houver `-wal` real não vazio antes de remover `-wal`/`-shm`.
4. **Compatibilidade de backups:** o formato do arquivo de backup (`VACUUM INTO`, schema v4) permanece **100% inalterado** — validado por fixture binária sintética v4 gerada pelo código anterior à correção (`crates/store-sqlite/tests/fixtures/backup-v4-legacy-synthetic.bin`).

---

## 1. Reprodução (Antes da Correção)

A falha observada originalmente no CI Ubuntu (`48056015585/job/147441604247`, `signal: 7, SIGBUS: access to undefined memory` em `phase6_backup_restore_tests`) foi reproduzida sistematicamente em loop de 200 execuções no `ubuntu-latest` ([Run `48184655115` / Job `147896377885`](https://github.com/FarrofaDeBacon/degrau/actions/runs/48184655115/job/147896377885)):

- **63/66 passaram; 3 falhas em 66 execuções** (interrompido após 3 falhas):
  - **Iteração 15 (`exit 101`):** `restore_lifecycle_...` linha 815 — `.pre-restore deve ser válido: Validation("[backup:corrupt] ...")`.
  - **Iteração 64 (`exit 135` = `128 + 7`):** **`Bus error (core dumped)` (`SIGBUS`)** no mesmo teste.
  - **Iteração 66 (`exit 101`):** `.pre-restore deve ser válido: Validation("[backup:corrupt] ...")`.

---

## 2. Causa Raiz (Código de Produção + `sqlx 0.8.6`)

A investigação no código do Degrau e do `sqlx 0.8.6` (`sqlx-core/src/pool/inner.rs:97-115`, `sqlx-core/src/pool/connection.rs:199-210, 275-327`, `sqlx-sqlite/src/connection/mod.rs:219-236`) identificou **três problemas acoplados**:

1. **Corrida em `sqlx::Pool::close().await` deixando conexões/worker threads vivas:**
   - Ao final de cada query em `&Pool<Sqlite>`, `Drop for PoolConnection` dispara `tokio::spawn(self.return_to_pool())`.
   - Se `pool.close().await` roda enquanto `return_to_pool()` já passou do check `is_closed()` e está suspenso em `ping().await`, `return_to_pool()` devolve a conexão para `idle_conns` e libera o permit. O loop `for permits in 1..=max_connections` de `PoolInner::close()` acorda na última iteração e **retorna com `pool.size() > 0` sem drenar `idle_conns` novamente**.
   - Quando `Pool` é dropado, `SqliteConnection` é dropado de forma síncrona **sem `worker.shutdown().await`**: a thread `sqlx-sqlite-worker-*` continua executando `sqlite3_close()` (checkpoint WAL + acesso ao `-shm` mapeado via `mmap()`).
   - No Linux, truncar ou sobrescrever `-shm` (`O_TRUNC`) enquanto o `mmap` ainda está ativo gera **`SIGBUS` (signal 7)**; renomear o `.db` e remover `-wal` enquanto o checkpoint de encerramento ainda não terminou gera **`.pre-restore` corrompido** (exatamente as 3 falhas reproduzidas acima).
2. **`inspect_sqlite_backup_with_max_version` usava `SqlitePool` (`crates/store-sqlite/src/backup.rs`):**
   - Sofria da mesma corrida no `pool.close().await` logo antes de `apply_pending_restore` mover `.restore-pending` e remover `-wal`/`-shm`, além de abrir arquivos frios sem `immutable(true)` / `PRAGMA mmap_size = 0`.
3. **Integridade de `.pre-restore` com WAL não checkpointado (`backup.rs` + `src-tauri/src/lib.rs`):**
   - `src-tauri/src/lib.rs` não fechava o `db_pool` em `tauri::RunEvent::Exit`, podendo encerrar o app com frames ainda no `-wal`.
   - No boot seguinte, `apply_pending_restore` fazia `rename(db_path, pre_restore)` e apagava `-wal`/`-shm` — descartando transações pendentes no WAL e arriscando deixar `.pre-restore` incompleto ou corrompido após um encerramento abrupto ou queda de energia.

---

## 3. Correção Aplicada

1. **`close_db_pool(&DbPool)` determinístico (`crates/store-sqlite/src/lib.rs`):**
   - Adquire uma conexão, executa `PRAGMA wal_checkpoint(TRUNCATE);` e fecha-a explicitamente com `conn.close().await` (`worker.shutdown().await`).
   - Chama `pool.close().await` em loop até `pool.size() == 0`, drenando qualquer conexão devolvida em corrida por `return_to_pool()` e garantindo que todas as worker threads SQLite encerraram e desmapearam `-shm` antes do retorno.
2. **Encerramento limpo no Tauri (`src-tauri/src/lib.rs`):**
   - Em `tauri::RunEvent::Exit`, executa `tauri::async_runtime::block_on(close_db_pool(&state.db_pool))`.
3. **Conexão direta em `inspect_sqlite_backup_with_max_version` (`crates/store-sqlite/src/backup.rs`):**
   - Substituído `SqlitePool` por `SqliteConnection` direta (`options.connect().await` + `conn.close().await` garantido), com `.pragma("mmap_size", "0")` e `.immutable(!has_valid_nonempty_wal(&wal_path(path)))` (evita criar/mapear `-shm` em backups autocontidos).
4. **Consolidação WAL em `apply_pending_restore` (`crates/store-sqlite/src/backup.rs`):**
   - Quando o banco anterior possui um `-wal` real não vazio (`has_valid_nonempty_wal`), consolida `.db + -wal` via `VACUUM INTO` em `.pre-restore.tmp` (com `SqliteConnection` direta + `conn.close().await`) e promove atomicamente para `.pre-restore` antes de remover o banco antigo e `-wal`/`-shm` (mantendo fallback seguro por `rename` caso o banco atual esteja corrompido).
5. **Teste de regressão (`crates/store-sqlite/tests/phase6_backup_restore_tests.rs`):**
   - Todos os fechamentos de pool migrados para `close_db_pool` (removido o retry paliativo de Windows).
   - Novo teste `regression_close_db_pool_unmaps_shm_deterministically_and_apply_pending_restore_preserves_uncheckpointed_wal`:
     - Parte 1: simula fechamento abrupto com aluno gravado apenas em `-wal` e comprova que `apply_pending_restore` gera `.pre-restore` íntegro preservando ambos os alunos.
     - Parte 2: executa 25 ciclos consecutivos de escrita WAL + `close_db_pool` + asserção `pool.size() == 0` + truncamento imediato de `-wal` e `-shm` sem `sleep` nem retry.

---

## 4. Prova 200/200 Execuções no Ubuntu CI

- **Run de prova 200/200:** [Run `48186939059` / Job `147904371343`](https://github.com/FarrofaDeBacon/degrau/actions/runs/48186939059/job/147904371343) (`Stress phase6_backup_restore_tests (200x ubuntu-latest)`):
  - **Resultado:** **`200/200` execuções verdes em `2m5s`** (`0` `SIGBUS`, `0` `.pre-restore` corrompidos — equivalendo a **5.000 ciclos de truncamento imediato de `-shm`** + **200 restaurações com WAL pendente** + **200 lifecycles completos**).
  - No mesmo run, os 3 jobs padrão (`Verify & E2E ubuntu-latest`, `Verify & E2E windows-latest` e `Build Tauri Desktop windows-latest`) também passaram **3/3 verdes**.
- Após a comprovação, o job temporário de 200 execuções foi removido de `.github/workflows/ci.yml`, mantendo o teste de regressão permanente em `phase6_backup_restore_tests.rs`.
