use crate::{map_sqlx_err, DbPool, CURRENT_MAX_MIGRATION, EMBEDDED_MIGRATOR};
use degrau_core::{BackupInfo, BackupValidationReason, CoreError, RestoreOutcome, Result};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{ConnectOptions, Connection, Row};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const SQLITE_HEADER_MAGIC: &[u8; 16] = b"SQLite format 3\0";
const SQLITE_MIN_HEADER_BYTES: u64 = 100;
const SQLITE_WAL_HEADER_BYTES: u64 = 32;
const SQLITE_WAL_MAGIC_LE: [u8; 4] = [0x37, 0x7f, 0x06, 0x82];
const SQLITE_WAL_MAGIC_BE: [u8; 4] = [0x37, 0x7f, 0x06, 0x83];

pub fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

pub fn backup_temp_path(dest: &Path) -> PathBuf {
    append_suffix(dest, ".tmp")
}

pub fn restore_pending_path(db_path: &Path) -> PathBuf {
    append_suffix(db_path, ".restore-pending")
}

pub fn restore_pending_tmp_path(db_path: &Path) -> PathBuf {
    append_suffix(db_path, ".restore-pending.tmp")
}

pub fn pre_restore_path(db_path: &Path) -> PathBuf {
    append_suffix(db_path, ".pre-restore")
}

pub fn pre_migration_path(db_path: &Path, from_version: i64) -> PathBuf {
    append_suffix(db_path, &format!(".pre-migration-v{from_version}"))
}

pub fn wal_path(db_path: &Path) -> PathBuf {
    append_suffix(db_path, "-wal")
}

pub fn shm_path(db_path: &Path) -> PathBuf {
    append_suffix(db_path, "-shm")
}

/// Retorna `true` se o arquivo `-wal` existir, tiver mais de 32 bytes (cabeçalho + ao menos 1 frame)
/// e começar com o número mágico oficial de WAL do SQLite (`0x377f0682` ou `0x377f0683`).
fn has_valid_nonempty_wal(wal: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(wal) else {
        return false;
    };
    if !meta.is_file() || meta.len() <= SQLITE_WAL_HEADER_BYTES {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(wal) else {
        return false;
    };
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic).is_ok()
        && (magic == SQLITE_WAL_MAGIC_LE || magic == SQLITE_WAL_MAGIC_BE)
}

/// Tenta consolidar um banco com WAL pendente em uma cópia autocontida via `VACUUM INTO`
/// usando uma conexão direta fechada deterministicamente via `conn.close().await`.
async fn consolidate_db_with_wal_into(
    db_path: &Path,
    dest: &Path,
) -> std::result::Result<(), String> {
    let tmp = backup_temp_path(dest);
    remove_file_best_effort(&tmp);

    let tmp_str = tmp
        .to_str()
        .ok_or_else(|| "Caminho temporário inválido para .pre-restore".to_string())?
        .to_string();

    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(false)
        .busy_timeout(Duration::from_secs(2))
        .pragma("mmap_size", "0");

    let mut conn = options
        .connect()
        .await
        .map_err(|e| format!("Falha ao abrir banco para consolidar WAL: {e}"))?;

    let vacuum_res = sqlx::query("VACUUM INTO ?")
        .bind(&tmp_str)
        .execute(&mut conn)
        .await;
    let _ = conn.close().await;

    if let Err(err) = vacuum_res {
        remove_file_best_effort(&tmp);
        return Err(format!("Falha no VACUUM INTO para .pre-restore: {err}"));
    }

    if let Err(err) = replace_file_atomic(&tmp, dest) {
        remove_file_best_effort(&tmp);
        return Err(format!("Falha ao promover .pre-restore consolidado: {err}"));
    }

    Ok(())
}

fn is_transient_windows_lock(err: &std::io::Error) -> bool {
    matches!(err.raw_os_error(), Some(5 | 32 | 33 | 1224))
        || err.kind() == std::io::ErrorKind::PermissionDenied
}

fn replace_file_atomic(src: &Path, dest: &Path) -> std::io::Result<()> {
    let mut last_err: Option<std::io::Error> = None;
    for attempt in 0..12_u32 {
        let attempt_res = match std::fs::rename(src, dest) {
            Ok(()) => Ok(()),
            Err(first_err) => {
                if dest.exists() && !is_transient_windows_lock(&first_err) {
                    std::fs::remove_file(dest)?;
                    std::fs::rename(src, dest)
                } else {
                    Err(first_err)
                }
            }
        };

        match attempt_res {
            Ok(()) => return Ok(()),
            Err(err) if is_transient_windows_lock(&err) && attempt + 1 < 12 => {
                last_err = Some(err);
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => return Err(err),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Falha ao substituir arquivo bloqueado",
        )
    }))
}

fn remove_file_best_effort(path: &Path) {
    for attempt in 0..8_u32 {
        match std::fs::remove_file(path) {
            Ok(()) => return,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(err) if is_transient_windows_lock(&err) && attempt + 1 < 8 => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => return,
        }
    }
}

/// Gera uma cópia consistente do banco SQLite usando `VACUUM INTO` em um arquivo `.tmp`
/// ao lado do destino e promove o arquivo por renomeação atômica.
/// Em caso de falha, limpa o temporário e nunca deixa arquivo parcial no destino.
pub async fn export_sqlite_backup(pool: &DbPool, dest: &Path) -> Result<u64> {
    let Some(parent) = dest.parent() else {
        return Err(CoreError::Validation(
            "Destino de backup inválido: diretório ausente.".to_string(),
        ));
    };
    if !parent.as_os_str().is_empty() && !parent.is_dir() {
        return Err(CoreError::Database(
            "Diretório de destino do backup não existe.".to_string(),
        ));
    }

    let temp_path = backup_temp_path(dest);
    if temp_path.exists() {
        std::fs::remove_file(&temp_path).map_err(|e| {
            CoreError::Database(format!(
                "Não foi possível remover arquivo temporário residual do backup: {e}"
            ))
        })?;
    }

    let temp_str = temp_path.to_str().ok_or_else(|| {
        CoreError::Validation("Caminho de destino do backup contém caracteres inválidos.".into())
    })?;

    if let Err(err) = sqlx::query("VACUUM INTO ?")
        .bind(temp_str)
        .execute(pool)
        .await
    {
        let _ = std::fs::remove_file(&temp_path);
        return Err(map_sqlx_err(err));
    }

    if let Err(err) = replace_file_atomic(&temp_path, dest) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(CoreError::Database(format!(
            "Não foi possível concluir a gravação do arquivo de backup: {err}"
        )));
    }

    let size_bytes = std::fs::metadata(dest)
        .map_err(|e| CoreError::Database(format!("Não foi possível ler o tamanho do backup: {e}")))?
        .len();

    Ok(size_bytes)
}

/// Valida um arquivo candidato de backup em modo estritamente somente leitura.
/// Retorna `BackupInfo` ou `CoreError::Validation` com motivo tipado (`BackupValidationReason`).
pub async fn inspect_sqlite_backup(path: &Path) -> Result<BackupInfo> {
    inspect_sqlite_backup_with_max_version(path, CURRENT_MAX_MIGRATION).await
}

pub async fn inspect_sqlite_backup_with_max_version(
    path: &Path,
    max_supported_migration: i64,
) -> Result<BackupInfo> {
    let meta = std::fs::metadata(path)
        .map_err(|_| CoreError::backup_validation(BackupValidationReason::NotSqlite))?;
    if !meta.is_file() {
        return Err(CoreError::backup_validation(
            BackupValidationReason::NotSqlite,
        ));
    }

    let file_size_bytes = meta.len();
    if file_size_bytes == 0 {
        return Err(CoreError::backup_validation(
            BackupValidationReason::NotSqlite,
        ));
    }

    {
        let mut file = std::fs::File::open(path)
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::NotSqlite))?;
        let mut header = [0_u8; 16];
        let mut read_total = 0;
        while read_total < header.len() {
            match file.read(&mut header[read_total..]) {
                Ok(0) => break,
                Ok(n) => read_total += n,
                Err(_) => {
                    return Err(CoreError::backup_validation(
                        BackupValidationReason::NotSqlite,
                    ));
                }
            }
        }
        if read_total < header.len() || &header != SQLITE_HEADER_MAGIC {
            return Err(CoreError::backup_validation(
                BackupValidationReason::NotSqlite,
            ));
        }
    }

    if file_size_bytes < SQLITE_MIN_HEADER_BYTES {
        return Err(CoreError::backup_validation(
            BackupValidationReason::Corrupt,
        ));
    }

    // Usa conexão direta (sem SqlitePool) fechada explicitamente por `conn.close().await`,
    // garantindo que a worker thread finalize `sqlite3_close()` + `munmap()` antes do retorno.
    // Quando não há `-wal` real ao lado, `immutable(true)` impede que o SQLite crie ou mapeie `-shm`.
    let has_wal = has_valid_nonempty_wal(&wal_path(path));
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .immutable(!has_wal)
        .create_if_missing(false)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(2))
        .pragma("mmap_size", "0");

    let mut conn = options
        .connect()
        .await
        .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?;

    let result = inspect_open_conn(&mut conn, file_size_bytes, max_supported_migration).await;
    let _ = conn.close().await;
    result
}

async fn inspect_open_conn(
    conn: &mut SqliteConnection,
    file_size_bytes: u64,
    max_supported_migration: i64,
) -> Result<BackupInfo> {
    // 1. PRAGMA integrity_check = "ok"
    let integrity_rows = sqlx::query("PRAGMA integrity_check;")
        .fetch_all(&mut *conn)
        .await
        .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?;

    if integrity_rows.len() != 1 {
        return Err(CoreError::backup_validation(
            BackupValidationReason::Corrupt,
        ));
    }
    let integrity_val: String = integrity_rows[0]
        .try_get(0)
        .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?;
    if integrity_val.to_lowercase() != "ok" {
        return Err(CoreError::backup_validation(
            BackupValidationReason::Corrupt,
        ));
    }

    // 2. PRAGMA foreign_key_check vazio
    let fk_rows = sqlx::query("PRAGMA foreign_key_check;")
        .fetch_all(&mut *conn)
        .await
        .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?;
    if !fk_rows.is_empty() {
        return Err(CoreError::backup_validation(
            BackupValidationReason::Corrupt,
        ));
    }

    // 3. Tabela _sqlx_migrations presente
    let has_migrations_table: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?;

    if has_migrations_table == 0 {
        return Err(CoreError::backup_validation(
            BackupValidationReason::ForeignSchema,
        ));
    }

    // 4. Versões e checksums das migrações
    let migration_rows =
        sqlx::query("SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version ASC")
            .fetch_all(&mut *conn)
            .await
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::ForeignSchema))?;

    if migration_rows.is_empty() {
        return Err(CoreError::backup_validation(
            BackupValidationReason::ForeignSchema,
        ));
    }

    let mut applied: Vec<(i64, Vec<u8>)> = Vec::with_capacity(migration_rows.len());
    let mut max_version: i64 = 0;

    for row in migration_rows {
        let version: i64 = row
            .try_get("version")
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::ForeignSchema))?;
        let checksum: Vec<u8> = row
            .try_get("checksum")
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::ForeignSchema))?;
        let success: i64 = row
            .try_get("success")
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::ForeignSchema))?;

        if success == 0 || version <= 0 {
            return Err(CoreError::backup_validation(
                BackupValidationReason::ForeignSchema,
            ));
        }

        if version > max_version {
            max_version = version;
        }
        applied.push((version, checksum));
    }

    if max_version > max_supported_migration {
        return Err(CoreError::backup_validation(
            BackupValidationReason::NewerThanApp,
        ));
    }

    let embedded_checksums: HashMap<i64, &[u8]> = EMBEDDED_MIGRATOR
        .iter()
        .map(|m| (m.version, m.checksum.as_ref()))
        .collect();

    let mut applied_versions = HashSet::with_capacity(applied.len());
    for (version, checksum) in &applied {
        let Some(expected_checksum) = embedded_checksums.get(version) else {
            return Err(CoreError::backup_validation(
                BackupValidationReason::ForeignSchema,
            ));
        };
        if checksum.as_slice() != *expected_checksum {
            return Err(CoreError::backup_validation(
                BackupValidationReason::ForeignSchema,
            ));
        }
        applied_versions.insert(*version);
    }

    // Todas as migrações embutidas com versão <= max_version devem estar aplicadas
    for embedded_version in embedded_checksums.keys() {
        if *embedded_version <= max_version && !applied_versions.contains(embedded_version) {
            return Err(CoreError::backup_validation(
                BackupValidationReason::ForeignSchema,
            ));
        }
    }

    // 5. Tabelas obrigatórias conforme a versão do arquivo
    let table_rows = sqlx::query("SELECT name FROM sqlite_master WHERE type = 'table'")
        .fetch_all(&mut *conn)
        .await
        .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?;

    let existing_tables: HashSet<String> = table_rows
        .into_iter()
        .filter_map(|r| r.try_get::<String, _>("name").ok())
        .collect();

    let mut required_tables = vec!["student", "setting", "audit_log"];
    if max_version >= 2 {
        required_tables.extend(["student_progress", "session", "block_result", "attempt"]);
    }
    if max_version >= 3 {
        required_tables.push("worksheet");
    }

    for required in required_tables {
        if !existing_tables.contains(required) {
            return Err(CoreError::backup_validation(
                BackupValidationReason::MissingTables,
            ));
        }
    }

    // 6. Resumo do candidato
    let students_raw: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM student WHERE deleted_at IS NULL AND active = 1")
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?;

    let blocks_raw: i64 = if max_version >= 2 {
        sqlx::query_scalar("SELECT COUNT(*) FROM block_result WHERE deleted_at IS NULL")
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?
    } else {
        0
    };

    let worksheets_raw: i64 = if max_version >= 3 {
        sqlx::query_scalar("SELECT COUNT(*) FROM worksheet WHERE deleted_at IS NULL")
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?
    } else {
        0
    };

    let last_activity_at: Option<String> = if max_version >= 2 {
        sqlx::query_scalar("SELECT MAX(created_at) FROM block_result WHERE deleted_at IS NULL")
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| CoreError::backup_validation(BackupValidationReason::Corrupt))?
    } else {
        None
    };

    Ok(BackupInfo {
        schema_version: max_version,
        students_count: u64::try_from(students_raw).unwrap_or(0),
        blocks_count: u64::try_from(blocks_raw).unwrap_or(0),
        worksheets_count: u64::try_from(worksheets_raw).unwrap_or(0),
        last_activity_at,
        file_size_bytes,
    })
}

/// Revalida o backup escolhido e copia-o atomicamente para `<db>.restore-pending`.
pub async fn stage_pending_restore(source: &Path, db_path: &Path) -> Result<()> {
    let _info = inspect_sqlite_backup(source).await?;

    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| {
                CoreError::Database(format!("Não foi possível preparar diretório de dados: {e}"))
            })?;
        }
    }

    let tmp = restore_pending_tmp_path(db_path);
    let pending = restore_pending_path(db_path);

    if tmp.exists() {
        let _ = std::fs::remove_file(&tmp);
    }

    if let Err(err) = std::fs::copy(source, &tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(CoreError::Database(format!(
            "Não foi possível copiar o backup para restauração pendente: {err}"
        )));
    }

    if let Err(err) = replace_file_atomic(&tmp, &pending) {
        let _ = std::fs::remove_file(&tmp);
        return Err(CoreError::Database(format!(
            "Não foi possível finalizar a preparação da restauração: {err}"
        )));
    }

    Ok(())
}

/// Executada no boot ANTES de abrir o pool SQLite (`init_db`).
/// Se `<db>.restore-pending` existir:
/// - Válido: move o banco atual para `<db>.pre-restore` (substituindo anterior), remove `-wal`/`-shm`,
///   move o pending para `<db>` e retorna `RestoreOutcome::Applied`.
/// - Inválido: remove o pending, preserva o banco atual, registra aviso e retorna `Discarded { reason }`.
/// - Ausente: no-op idempotente (`NothingPending`).
pub async fn apply_pending_restore(db_path: &Path) -> Result<RestoreOutcome> {
    let pending = restore_pending_path(db_path);
    if !pending.exists() {
        return Ok(RestoreOutcome::NothingPending);
    }

    match inspect_sqlite_backup(&pending).await {
        Err(err) => {
            let reason = err
                .backup_validation_reason()
                .unwrap_or(BackupValidationReason::Corrupt);
            remove_file_best_effort(&pending);
            tracing::warn!(
                reason = %reason,
                "Backup pendente inválido foi descartado no boot; banco atual preservado"
            );
            Ok(RestoreOutcome::Discarded { reason })
        }
        Ok(_info) => {
            let pre_restore = pre_restore_path(db_path);
            let had_existing_db = db_path.exists();

            if had_existing_db {
                // Se o banco anterior ainda possui um `-wal` real (ex.: fechamento abrupto ou queda de energia),
                // consolida `.db + -wal` via VACUUM INTO em `.pre-restore` antes de descartar `-wal`/`-shm`,
                // impedindo perda de transações pendentes ou corrupção da cópia de segurança.
                let consolidated = if has_valid_nonempty_wal(&wal_path(db_path)) {
                    consolidate_db_with_wal_into(db_path, &pre_restore)
                        .await
                        .is_ok()
                } else {
                    false
                };

                if consolidated {
                    remove_file_best_effort(db_path);
                } else {
                    replace_file_atomic(db_path, &pre_restore).map_err(|e| {
                        CoreError::Database(format!(
                            "Não foi possível criar cópia de segurança antes da restauração: {e}"
                        ))
                    })?;
                }
            }

            remove_file_best_effort(&wal_path(db_path));
            remove_file_best_effort(&shm_path(db_path));

            if let Err(err) = replace_file_atomic(&pending, db_path) {
                if had_existing_db && pre_restore.exists() && !db_path.exists() {
                    let _ = replace_file_atomic(&pre_restore, db_path);
                }
                return Err(CoreError::Database(format!(
                    "Não foi possível mover o backup pendente para o local do banco: {err}"
                )));
            }

            tracing::info!("Restauração pendente aplicada com sucesso antes da abertura do banco");
            Ok(RestoreOutcome::Applied)
        }
    }
}

pub async fn query_schema_version(pool: &DbPool) -> Result<i64> {
    let version: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations WHERE success = 1",
    )
    .fetch_one(pool)
    .await
    .map_err(map_sqlx_err)?;
    Ok(version)
}
