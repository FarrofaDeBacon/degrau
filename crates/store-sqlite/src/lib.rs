pub mod backup;
pub mod reports;

use async_trait::async_trait;
use chrono::Utc;
use degrau_core::{
    AttemptRecord, AuditLogEntry, AuditStore, BackupInfo, BackupStore, BlockOrigin,
    BlockResultRecord, BlockStore, CoreError, CreateAuditLogInput, Outcome, ProgressStore, Result,
    SessionOrigin, SessionRecord, SessionStore, Setting, SettingStore, StageId, StoreBundle,
    Student, StudentProgressRecord, StudentStore, Track, TransactionManager, TxStoreBundle,
    WorksheetKind, WorksheetRecord, WorksheetStatus, WorksheetStore,
};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Pool, Row, Sqlite};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

pub use backup::{
    apply_pending_restore, backup_temp_path, export_sqlite_backup, inspect_sqlite_backup,
    inspect_sqlite_backup_with_max_version, pre_migration_path, pre_restore_path,
    query_schema_version, restore_pending_path, shm_path, stage_pending_restore, wal_path,
};
pub use sqlx;
pub type DbPool = Pool<Sqlite>;
pub const CURRENT_MAX_MIGRATION: i64 = 4;
pub static EMBEDDED_MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

pub(crate) fn map_sqlx_err(err: sqlx::Error) -> CoreError {
    match &err {
        sqlx::Error::Database(db_err) => {
            if let Some(code) = db_err.code() {
                match code.as_ref() {
                    // SQLite BUSY (5) e códigos estendidos: 261, 517, 773
                    // SQLite LOCKED (6) e códigos estendidos: 262, 518
                    "5" | "6" | "261" | "517" | "773" | "262" | "518" => {
                        return CoreError::TransientConflict(format!(
                            "SQLite ocupado ou bloqueado (código {code}): {}",
                            db_err.message()
                        ));
                    }
                    // SQLite UNIQUE (2067) e PRIMARY KEY (1555)
                    "2067" | "1555" => {
                        return CoreError::Conflict("Registro conflitante já existe.".to_string());
                    }
                    // SQLite FOREIGN KEY (787)
                    "787" => {
                        return CoreError::Validation(
                            "Registro relacionado não encontrado ou inválido.".to_string(),
                        );
                    }
                    // SQLite CHECK constraint (275)
                    "275" => {
                        return CoreError::Validation(
                            "Operação viola restrição de integridade do banco.".to_string(),
                        );
                    }
                    _ => {}
                }
            }
            tracing::error!(
                code = db_err.code().as_deref().unwrap_or("none"),
                "Erro interno de banco de dados SQLite não mapeado"
            );
            CoreError::Database("Erro interno de banco de dados. Operação cancelada.".to_string())
        }
        sqlx::Error::PoolTimedOut => {
            CoreError::TransientConflict("Timeout ao adquirir conexão do pool".to_string())
        }
        _ => {
            tracing::error!("Erro interno sqlx não mapeado");
            CoreError::Database("Erro interno de banco de dados. Operação cancelada.".to_string())
        }
    }
}

/// Consulta a maior versão de migração já aplicada com sucesso, ou `0` se ainda não houver tabela `_sqlx_migrations`.
async fn detect_applied_migration_version(pool: &DbPool) -> Result<i64> {
    let has_table: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(pool)
    .await
    .map_err(map_sqlx_err)?;

    if has_table == 0 {
        return Ok(0);
    }

    let max_version: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations WHERE success = 1",
    )
    .fetch_one(pool)
    .await
    .map_err(map_sqlx_err)?;

    Ok(max_version)
}

/// Se o banco já existir em disco com versão inferior à embutida, cria uma cópia consistente
/// em `<db>.pre-migration-v<N>` (mantendo apenas a mais recente por versão de origem) antes de migrar.
async fn create_pre_migration_backup_if_needed(pool: &DbPool, db_path: &Path) -> Result<()> {
    let applied = detect_applied_migration_version(pool).await?;
    if applied <= 0 || applied >= CURRENT_MAX_MIGRATION {
        return Ok(());
    }

    let dest = pre_migration_path(db_path, applied);
    tracing::info!(
        source_version = applied,
        target_version = CURRENT_MAX_MIGRATION,
        "Criando cópia automática de segurança antes de migrar o banco local"
    );

    if let Err(err) = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);")
        .execute(pool)
        .await
    {
        tracing::error!(
            source_version = applied,
            error = %err,
            "Falha no checkpoint do WAL antes da cópia pré-migração"
        );
        return Err(CoreError::Migration(
            "Não foi possível preparar a cópia de segurança automática antes de atualizar o banco de dados."
                .to_string(),
        ));
    }

    if let Err(err) = export_sqlite_backup(pool, &dest).await {
        tracing::error!(
            source_version = applied,
            error = %err,
            "Falha ao gravar cópia automática pré-migração"
        );
        return Err(CoreError::Migration(
            "Não foi possível gravar a cópia de segurança automática antes de atualizar o banco de dados."
                .to_string(),
        ));
    }

    Ok(())
}

/// Inicializa o banco de dados SQLite em arquivo com WAL e `foreign_keys = ON`.
pub async fn init_db(db_path: &Path) -> Result<DbPool> {
    let existed_before = db_path.exists()
        && std::fs::metadata(db_path)
            .map(|m| m.len() > 0)
            .unwrap_or(false);

    let connection_options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(std::time::Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(connection_options)
        .await
        .map_err(map_sqlx_err)?;

    if existed_before {
        create_pre_migration_backup_if_needed(&pool, db_path).await?;
    }

    run_migrations(&pool).await?;

    Ok(pool)
}

/// Inicializa um banco SQLite em memória isolado para testes automatizados.
pub async fn init_memory_db() -> Result<DbPool> {
    let connection_options = SqliteConnectOptions::from_str("sqlite::memory:")
        .map_err(map_sqlx_err)?
        .foreign_keys(true)
        .busy_timeout(std::time::Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(connection_options)
        .await
        .map_err(map_sqlx_err)?;

    run_migrations(&pool).await?;

    Ok(pool)
}

pub async fn run_migrations(pool: &DbPool) -> Result<()> {
    // No sqlx-sqlite 0.8.6, `Migrate::apply` sempre envolve cada migração em `BEGIN ... COMMIT`
    // (ignorando `-- no-transaction`), e no SQLite `PRAGMA foreign_keys` não tem efeito dentro
    // de uma transação. Por isso alternamos `foreign_keys` fora da transação na mesma conexão
    // dedicada ao migrador e validamos `PRAGMA foreign_key_check` imediatamente após restaurar ON
    // (ver ADR-0009).
    let mut conn = pool.acquire().await.map_err(map_sqlx_err)?;

    sqlx::query("PRAGMA foreign_keys = OFF;")
        .execute(&mut *conn)
        .await
        .map_err(|e| CoreError::Migration(e.to_string()))?;

    let mig_result = EMBEDDED_MIGRATOR.run_direct(&mut *conn).await;

    let restore_fk_result = sqlx::query("PRAGMA foreign_keys = ON;")
        .execute(&mut *conn)
        .await;

    mig_result.map_err(|e| CoreError::Migration(e.to_string()))?;
    restore_fk_result.map_err(|e| CoreError::Migration(e.to_string()))?;

    let fk_violations = sqlx::query("PRAGMA foreign_key_check;")
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| CoreError::Migration(e.to_string()))?;
    if !fk_violations.is_empty() {
        return Err(CoreError::Migration(format!(
            "Verificação de integridade referencial falhou após migração ({} violação(ões)).",
            fk_violations.len()
        )));
    }

    Ok(())
}

/// Fecha o pool SQLite de forma determinística: executa checkpoint do WAL (`TRUNCATE`)
/// e drena todas as conexões via `sqlx::Pool::close()` até `pool.size() == 0`,
/// contornando a condição de corrida do `sqlx 0.8.6` (`PoolInner::close` vs `return_to_pool`)
/// que podia deixar worker threads acessando `-shm` (`mmap`) após `pool.close().await`.
pub async fn close_db_pool(pool: &DbPool) {
    if let Ok(mut conn) = pool.acquire().await {
        let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);")
            .execute(&mut *conn)
            .await;
        let _ = conn.close().await;
    }
    pool.close().await;
    for attempt in 0..64_u32 {
        if pool.size() == 0 {
            break;
        }
        if attempt < 16 {
            tokio::task::yield_now().await;
        } else {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        pool.close().await;
    }
}

#[derive(Clone)]
pub enum SqliteExecutor {
    Pool(DbPool),
    Tx(Arc<tokio::sync::Mutex<Option<sqlx::Transaction<'static, Sqlite>>>>),
}

impl SqliteExecutor {
    pub async fn fetch_optional<'a>(
        &self,
        query: sqlx::query::Query<'a, Sqlite, sqlx::sqlite::SqliteArguments<'a>>,
    ) -> Result<Option<sqlx::sqlite::SqliteRow>> {
        match self {
            Self::Pool(pool) => query.fetch_optional(pool).await.map_err(map_sqlx_err),
            Self::Tx(tx) => {
                let mut guard = tx.lock().await;
                let tx = guard.as_mut().ok_or_else(|| {
                    CoreError::Database("Transação SQLite já foi finalizada ou abortada".into())
                })?;
                query.fetch_optional(&mut **tx).await.map_err(map_sqlx_err)
            }
        }
    }

    pub async fn fetch_all<'a>(
        &self,
        query: sqlx::query::Query<'a, Sqlite, sqlx::sqlite::SqliteArguments<'a>>,
    ) -> Result<Vec<sqlx::sqlite::SqliteRow>> {
        match self {
            Self::Pool(pool) => query.fetch_all(pool).await.map_err(map_sqlx_err),
            Self::Tx(tx) => {
                let mut guard = tx.lock().await;
                let tx = guard.as_mut().ok_or_else(|| {
                    CoreError::Database("Transação SQLite já foi finalizada ou abortada".into())
                })?;
                query.fetch_all(&mut **tx).await.map_err(map_sqlx_err)
            }
        }
    }

    pub async fn fetch_one<'a>(
        &self,
        query: sqlx::query::Query<'a, Sqlite, sqlx::sqlite::SqliteArguments<'a>>,
    ) -> Result<sqlx::sqlite::SqliteRow> {
        match self {
            Self::Pool(pool) => query.fetch_one(pool).await.map_err(map_sqlx_err),
            Self::Tx(tx) => {
                let mut guard = tx.lock().await;
                let tx = guard.as_mut().ok_or_else(|| {
                    CoreError::Database("Transação SQLite já foi finalizada ou abortada".into())
                })?;
                query.fetch_one(&mut **tx).await.map_err(map_sqlx_err)
            }
        }
    }

    pub async fn execute<'a>(
        &self,
        query: sqlx::query::Query<'a, Sqlite, sqlx::sqlite::SqliteArguments<'a>>,
    ) -> Result<sqlx::sqlite::SqliteQueryResult> {
        match self {
            Self::Pool(pool) => query.execute(pool).await.map_err(map_sqlx_err),
            Self::Tx(tx) => {
                let mut guard = tx.lock().await;
                let tx = guard.as_mut().ok_or_else(|| {
                    CoreError::Database("Transação SQLite já foi finalizada ou abortada".into())
                })?;
                query.execute(&mut **tx).await.map_err(map_sqlx_err)
            }
        }
    }
}

#[derive(Clone)]
pub struct SqliteTxManager {
    pub pool: DbPool,
}

#[async_trait]
impl TransactionManager for SqliteTxManager {
    async fn begin_transaction(&self) -> Result<Box<dyn TxStoreBundle>> {
        let tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(map_sqlx_err)?;
        let tx_mutex = Arc::new(tokio::sync::Mutex::new(Some(tx)));
        let store = SqliteStore {
            executor: SqliteExecutor::Tx(tx_mutex.clone()),
            db_path: None,
        };
        let arc = Arc::new(store);
        Ok(Box::new(SqliteTxStoreBundle {
            tx: tx_mutex,
            students: arc.clone(),
            settings: arc.clone(),
            audit: arc.clone(),
            progress: arc.clone(),
            blocks: arc.clone(),
            sessions: arc.clone(),
            worksheets: arc,
        }))
    }
}

pub struct SqliteTxStoreBundle {
    pub(crate) tx: Arc<tokio::sync::Mutex<Option<sqlx::Transaction<'static, Sqlite>>>>,
    pub students: Arc<dyn StudentStore>,
    pub settings: Arc<dyn SettingStore>,
    pub audit: Arc<dyn AuditStore>,
    pub progress: Arc<dyn ProgressStore>,
    pub blocks: Arc<dyn BlockStore>,
    pub sessions: Arc<dyn SessionStore>,
    pub worksheets: Arc<dyn WorksheetStore>,
}

#[async_trait]
impl TxStoreBundle for SqliteTxStoreBundle {
    fn students(&self) -> &dyn StudentStore {
        self.students.as_ref()
    }

    fn settings(&self) -> &dyn SettingStore {
        self.settings.as_ref()
    }

    fn audit(&self) -> &dyn AuditStore {
        self.audit.as_ref()
    }

    fn progress(&self) -> &dyn ProgressStore {
        self.progress.as_ref()
    }

    fn blocks(&self) -> &dyn BlockStore {
        self.blocks.as_ref()
    }

    fn sessions(&self) -> &dyn SessionStore {
        self.sessions.as_ref()
    }

    fn worksheets(&self) -> &dyn WorksheetStore {
        self.worksheets.as_ref()
    }

    async fn commit(self: Box<Self>) -> Result<()> {
        let mut guard = self.tx.lock().await;
        if let Some(tx) = guard.take() {
            tx.commit().await.map_err(map_sqlx_err)?;
        }
        Ok(())
    }

    async fn rollback(self: Box<Self>) -> Result<()> {
        let mut guard = self.tx.lock().await;
        if let Some(tx) = guard.take() {
            tx.rollback().await.map_err(map_sqlx_err)?;
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct SqliteStore {
    executor: SqliteExecutor,
    db_path: Option<PathBuf>,
}

impl SqliteStore {
    pub fn new(pool: DbPool) -> Self {
        Self {
            executor: SqliteExecutor::Pool(pool),
            db_path: None,
        }
    }

    pub fn with_db_path(pool: DbPool, db_path: PathBuf) -> Self {
        Self {
            executor: SqliteExecutor::Pool(pool),
            db_path: Some(db_path),
        }
    }

    pub fn from_executor(executor: SqliteExecutor) -> Self {
        Self {
            executor,
            db_path: None,
        }
    }

    pub fn into_bundle(self) -> StoreBundle {
        let tx_manager: Option<Arc<dyn TransactionManager>> = match &self.executor {
            SqliteExecutor::Pool(pool) => Some(Arc::new(SqliteTxManager { pool: pool.clone() })),
            SqliteExecutor::Tx(_) => None,
        };
        let arc = Arc::new(self);
        StoreBundle {
            students: arc.clone(),
            settings: arc.clone(),
            audit: arc.clone(),
            progress: arc.clone(),
            blocks: arc.clone(),
            sessions: arc.clone(),
            worksheets: arc.clone(),
            backup: Some(arc.clone()),
            reports: Some(arc),
            tx_manager,
        }
    }
}

fn map_student_row(r: sqlx::sqlite::SqliteRow) -> Student {
    let active_int: i64 = r.get("active");
    let birth_year: Option<i64> = r.get("birth_year");
    Student {
        id: r.get("id"),
        name: r.get("name"),
        birth_year: birth_year.and_then(|v| i32::try_from(v).ok()),
        active: active_int != 0,
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
        deleted_at: r.get("deleted_at"),
    }
}

fn outcome_to_str(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Advance => "advance",
        Outcome::Repeat => "repeat",
        Outcome::Regress => "regress",
    }
}

fn outcome_from_str(raw: &str) -> Result<Outcome> {
    match raw {
        "advance" => Ok(Outcome::Advance),
        "repeat" => Ok(Outcome::Repeat),
        "regress" => Ok(Outcome::Regress),
        other => Err(CoreError::Database(format!(
            "Outcome inválido persistido no banco: '{other}'"
        ))),
    }
}

fn map_progress_row(r: sqlx::sqlite::SqliteRow) -> Result<StudentProgressRecord> {
    let track_raw: String = r.get("track");
    let stage_raw: String = r.get("current_stage_id");
    let consecutive_raw: i64 = r.get("consecutive_approvals");
    let tightened_int: i64 = r.get("time_goal_tightened");
    let placed_int: i64 = r.get("placed_by_placement");

    Ok(StudentProgressRecord {
        id: r.get("id"),
        student_id: r.get("student_id"),
        track: Track::from_str(&track_raw)?,
        current_stage_id: StageId::from_str(&stage_raw)?,
        consecutive_approvals: u32::try_from(consecutive_raw).unwrap_or(0),
        time_goal_tightened: tightened_int != 0,
        placed_by_placement: placed_int != 0,
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
        deleted_at: r.get("deleted_at"),
    })
}

pub(crate) fn map_block_result_row(r: sqlx::sqlite::SqliteRow) -> Result<BlockResultRecord> {
    let track_raw: String = r.get("track");
    let stage_raw: String = r.get("stage_id");
    let origin_raw: String = r.get("origin");
    let outcome_raw: String = r.get("outcome");
    let question_count: i64 = r.get("question_count");
    let correct_count: i64 = r.get("correct_count");
    let total_seconds: i64 = r.get("total_seconds");
    let avg_seconds: i64 = r.get("avg_seconds_per_question");
    let engine_version: i64 = r.get("engine_version");

    Ok(BlockResultRecord {
        id: r.get("id"),
        student_id: r.get("student_id"),
        track: Track::from_str(&track_raw)?,
        stage_id: StageId::from_str(&stage_raw)?,
        origin: BlockOrigin::from_str(&origin_raw)?,
        session_id: r.get("session_id"),
        worksheet_id: r.get("worksheet_id"),
        seed: r.get("seed"),
        question_count: u32::try_from(question_count).unwrap_or(0),
        correct_count: u32::try_from(correct_count).unwrap_or(0),
        total_seconds: u32::try_from(total_seconds).unwrap_or(0),
        avg_seconds_per_question: u32::try_from(avg_seconds).unwrap_or(0),
        outcome: outcome_from_str(&outcome_raw)?,
        engine_version: u32::try_from(engine_version).unwrap_or(1),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
        deleted_at: r.get("deleted_at"),
    })
}

fn map_worksheet_row(r: sqlx::sqlite::SqliteRow) -> Result<WorksheetRecord> {
    let track_raw: String = r.get("track");
    let stage_raw: Option<String> = r.get("stage_id");
    let kind_raw: String = r.get("kind");
    let status_raw: String = r.get("status");
    let question_count: i64 = r.get("question_count");
    let engine_version: i64 = r.get("engine_version");
    let printed_count: i64 = r.get("printed_count");
    let total_seconds: Option<i64> = r.get("total_seconds");

    let stage_id = match stage_raw {
        Some(raw) => Some(StageId::from_str(&raw)?),
        None => None,
    };

    Ok(WorksheetRecord {
        id: r.get("id"),
        short_code: r.get("short_code"),
        student_id: r.get("student_id"),
        track: Track::from_str(&track_raw)?,
        stage_id,
        kind: WorksheetKind::from_str(&kind_raw)?,
        question_count: u32::try_from(question_count).unwrap_or(0),
        seed: r.get("seed"),
        engine_version: u32::try_from(engine_version).unwrap_or(1),
        items_json: r.get("items_json"),
        status: WorksheetStatus::from_str(&status_raw)?,
        printed_count: u32::try_from(printed_count).unwrap_or(0),
        graded_at: r.get("graded_at"),
        total_seconds: total_seconds.and_then(|v| u32::try_from(v).ok()),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
        deleted_at: r.get("deleted_at"),
    })
}

fn map_session_row(r: sqlx::sqlite::SqliteRow) -> Result<SessionRecord> {
    let origin_raw: String = r.get("origin");
    Ok(SessionRecord {
        id: r.get("id"),
        student_id: r.get("student_id"),
        started_at: r.get("started_at"),
        ended_at: r.get("ended_at"),
        origin: SessionOrigin::from_str(&origin_raw)?,
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
        deleted_at: r.get("deleted_at"),
    })
}

fn map_attempt_row(r: sqlx::sqlite::SqliteRow) -> Result<AttemptRecord> {
    let stage_raw: String = r.get("stage_id");
    let origin_raw: String = r.get("origin");
    let position: i64 = r.get("position");
    let is_correct_int: i64 = r.get("is_correct");
    let elapsed_ms_raw: Option<i64> = r.get("elapsed_ms");

    Ok(AttemptRecord {
        id: r.get("id"),
        block_result_id: r.get("block_result_id"),
        student_id: r.get("student_id"),
        stage_id: StageId::from_str(&stage_raw)?,
        origin: BlockOrigin::from_str(&origin_raw)?,
        position: u32::try_from(position).unwrap_or(0),
        prompt: r.get("prompt"),
        expected_answer: r.get("expected_answer"),
        given_answer: r.get("given_answer"),
        is_correct: is_correct_int != 0,
        elapsed_ms: elapsed_ms_raw.and_then(|v| u32::try_from(v).ok()),
        error_tag: r.get("error_tag"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
        deleted_at: r.get("deleted_at"),
    })
}

#[async_trait]
impl StudentStore for SqliteStore {
    async fn list(&self, include_inactive: bool) -> Result<Vec<Student>> {
        let sql = if include_inactive {
            r#"
            SELECT id, name, birth_year, active, created_at, updated_at, deleted_at
            FROM student
            WHERE deleted_at IS NULL
            ORDER BY name COLLATE NOCASE ASC
            "#
        } else {
            r#"
            SELECT id, name, birth_year, active, created_at, updated_at, deleted_at
            FROM student
            WHERE deleted_at IS NULL AND active = 1
            ORDER BY name COLLATE NOCASE ASC
            "#
        };
        let rows = self.executor.fetch_all(sqlx::query(sql)).await?;
        Ok(rows.into_iter().map(map_student_row).collect())
    }

    async fn count_active(&self) -> Result<u64> {
        let row = self
            .executor
            .fetch_one(sqlx::query(
                r#"
                SELECT COUNT(*) AS cnt
                FROM student
                WHERE deleted_at IS NULL AND active = 1
                "#,
            ))
            .await?;
        let count: i64 = row.get("cnt");
        Ok(u64::try_from(count).unwrap_or(0))
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Student>> {
        let row = self
            .executor
            .fetch_optional(
                sqlx::query(
                    r#"
                    SELECT id, name, birth_year, active, created_at, updated_at, deleted_at
                    FROM student
                    WHERE id = ? AND deleted_at IS NULL
                    LIMIT 1
                    "#,
                )
                .bind(id),
            )
            .await?;
        Ok(row.map(map_student_row))
    }

    async fn find_by_name(&self, name: &str) -> Result<Option<Student>> {
        let row = self
            .executor
            .fetch_optional(
                sqlx::query(
                    r#"
                    SELECT id, name, birth_year, active, created_at, updated_at, deleted_at
                    FROM student
                    WHERE name = ? COLLATE NOCASE AND deleted_at IS NULL
                    LIMIT 1
                    "#,
                )
                .bind(name),
            )
            .await?;
        Ok(row.map(map_student_row))
    }

    async fn create(&self, student: &Student) -> Result<Student> {
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO student (
                        id, name, birth_year, active, created_at, updated_at, deleted_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(&student.id)
                .bind(&student.name)
                .bind(student.birth_year.map(i64::from))
                .bind(if student.active { 1_i64 } else { 0_i64 })
                .bind(&student.created_at)
                .bind(&student.updated_at)
                .bind(&student.deleted_at),
            )
            .await?;
        Ok(student.clone())
    }

    async fn update(&self, student: &Student) -> Result<Student> {
        let res = self
            .executor
            .execute(
                sqlx::query(
                    r#"
                    UPDATE student
                    SET name = ?, birth_year = ?, active = ?, updated_at = ?
                    WHERE id = ? AND deleted_at IS NULL
                    "#,
                )
                .bind(&student.name)
                .bind(student.birth_year.map(i64::from))
                .bind(if student.active { 1_i64 } else { 0_i64 })
                .bind(&student.updated_at)
                .bind(&student.id),
            )
            .await?;

        if res.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!("Aluno {}", student.id)));
        }

        StudentStore::find_by_id(self, &student.id)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Aluno {}", student.id)))
    }

    async fn soft_delete(&self, id: &str, deleted_at: &str) -> Result<()> {
        let res = self
            .executor
            .execute(
                sqlx::query(
                    r#"
                    UPDATE student
                    SET deleted_at = ?, active = 0, updated_at = ?
                    WHERE id = ? AND deleted_at IS NULL
                    "#,
                )
                .bind(deleted_at)
                .bind(deleted_at)
                .bind(id),
            )
            .await?;

        if res.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!("Aluno {id}")));
        }

        Ok(())
    }
}

#[async_trait]
impl SettingStore for SqliteStore {
    async fn get(&self, key: &str) -> Result<Option<Setting>> {
        let row = self
            .executor
            .fetch_optional(
                sqlx::query(
                    r#"
                    SELECT id, setting_key, setting_value, created_at, updated_at
                    FROM setting
                    WHERE setting_key = ?
                    LIMIT 1
                    "#,
                )
                .bind(key),
            )
            .await?;

        Ok(row.map(|r| Setting {
            id: r.get("id"),
            setting_key: r.get("setting_key"),
            setting_value: r.get("setting_value"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        }))
    }

    async fn set(&self, setting: &Setting) -> Result<Setting> {
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO setting (id, setting_key, setting_value, created_at, updated_at)
                    VALUES (?, ?, ?, ?, ?)
                    ON CONFLICT(setting_key) DO UPDATE SET
                        setting_value = excluded.setting_value,
                        updated_at = excluded.updated_at
                    "#,
                )
                .bind(&setting.id)
                .bind(&setting.setting_key)
                .bind(&setting.setting_value)
                .bind(&setting.created_at)
                .bind(&setting.updated_at),
            )
            .await?;

        self.get(&setting.setting_key)
            .await?
            .ok_or_else(|| CoreError::Database("Falha ao reler configuração salva.".to_string()))
    }

    async fn delete(&self, key: &str) -> Result<()> {
        self.executor
            .execute(sqlx::query("DELETE FROM setting WHERE setting_key = ?").bind(key))
            .await?;
        Ok(())
    }

    async fn list(&self) -> Result<Vec<Setting>> {
        let rows = self
            .executor
            .fetch_all(sqlx::query(
                r#"
                SELECT id, setting_key, setting_value, created_at, updated_at
                FROM setting
                ORDER BY setting_key ASC
                "#,
            ))
            .await?;

        Ok(rows
            .into_iter()
            .map(|r| Setting {
                id: r.get("id"),
                setting_key: r.get("setting_key"),
                setting_value: r.get("setting_value"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect())
    }
}

#[async_trait]
impl AuditStore for SqliteStore {
    async fn record(&self, entry: &CreateAuditLogInput) -> Result<AuditLogEntry> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO audit_log (
                        id, action, entity, entity_id, created_at, updated_at, deleted_at
                    ) VALUES (?, ?, ?, ?, ?, ?, NULL)
                    "#,
                )
                .bind(&id)
                .bind(&entry.action)
                .bind(&entry.entity)
                .bind(&entry.entity_id)
                .bind(&now)
                .bind(&now),
            )
            .await?;

        Ok(AuditLogEntry {
            id,
            action: entry.action.clone(),
            entity: entry.entity.clone(),
            entity_id: entry.entity_id.clone(),
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
        })
    }

    async fn list_recent(&self, limit: u32) -> Result<Vec<AuditLogEntry>> {
        let rows = self
            .executor
            .fetch_all(
                sqlx::query(
                    r#"
                    SELECT id, action, entity, entity_id, created_at, updated_at, deleted_at
                    FROM audit_log
                    WHERE deleted_at IS NULL
                    ORDER BY id DESC
                    LIMIT ?
                    "#,
                )
                .bind(i64::from(limit)),
            )
            .await?;

        Ok(rows
            .into_iter()
            .map(|r| AuditLogEntry {
                id: r.get("id"),
                action: r.get("action"),
                entity: r.get("entity"),
                entity_id: r.get("entity_id"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                deleted_at: r.get("deleted_at"),
            })
            .collect())
    }
}

#[async_trait]
impl ProgressStore for SqliteStore {
    async fn get_by_student_and_track(
        &self,
        student_id: &str,
        track: Track,
    ) -> Result<Option<StudentProgressRecord>> {
        let row = self
            .executor
            .fetch_optional(
                sqlx::query(
                    r#"
                    SELECT id, student_id, track, current_stage_id, consecutive_approvals,
                           time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at
                    FROM student_progress
                    WHERE student_id = ? AND track = ? AND deleted_at IS NULL
                    LIMIT 1
                    "#,
                )
                .bind(student_id)
                .bind(track.as_str()),
            )
            .await?;

        match row {
            Some(r) => Ok(Some(map_progress_row(r)?)),
            None => Ok(None),
        }
    }

    async fn list_by_student(&self, student_id: &str) -> Result<Vec<StudentProgressRecord>> {
        let rows = self
            .executor
            .fetch_all(
                sqlx::query(
                    r#"
                    SELECT id, student_id, track, current_stage_id, consecutive_approvals,
                           time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at
                    FROM student_progress
                    WHERE student_id = ? AND deleted_at IS NULL
                    ORDER BY track ASC
                    "#,
                )
                .bind(student_id),
            )
            .await?;

        rows.into_iter().map(map_progress_row).collect()
    }

    async fn upsert(&self, record: &StudentProgressRecord) -> Result<StudentProgressRecord> {
        let stage_str = record.current_stage_id.to_string();
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO student_progress (
                        id, student_id, track, current_stage_id, consecutive_approvals,
                        time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)
                    ON CONFLICT(student_id, track) WHERE deleted_at IS NULL DO UPDATE SET
                        current_stage_id = excluded.current_stage_id,
                        consecutive_approvals = excluded.consecutive_approvals,
                        time_goal_tightened = excluded.time_goal_tightened,
                        placed_by_placement = excluded.placed_by_placement,
                        updated_at = excluded.updated_at
                    "#,
                )
                .bind(&record.id)
                .bind(&record.student_id)
                .bind(record.track.as_str())
                .bind(&stage_str)
                .bind(i64::from(record.consecutive_approvals))
                .bind(if record.time_goal_tightened {
                    1_i64
                } else {
                    0_i64
                })
                .bind(if record.placed_by_placement {
                    1_i64
                } else {
                    0_i64
                })
                .bind(&record.created_at)
                .bind(&record.updated_at),
            )
            .await?;

        self.get_by_student_and_track(&record.student_id, record.track)
            .await?
            .ok_or_else(|| CoreError::Database("Falha ao reler progresso salvo.".to_string()))
    }
}

#[async_trait]
impl BlockStore for SqliteStore {
    async fn insert_block_result(&self, result: &BlockResultRecord) -> Result<BlockResultRecord> {
        let stage_str = result.stage_id.to_string();
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO block_result (
                        id, student_id, track, stage_id, origin, session_id, worksheet_id,
                        seed, question_count, correct_count, total_seconds, avg_seconds_per_question,
                        outcome, engine_version, created_at, updated_at, deleted_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(&result.id)
                .bind(&result.student_id)
                .bind(result.track.as_str())
                .bind(&stage_str)
                .bind(result.origin.as_str())
                .bind(&result.session_id)
                .bind(&result.worksheet_id)
                .bind(&result.seed)
                .bind(i64::from(result.question_count))
                .bind(i64::from(result.correct_count))
                .bind(i64::from(result.total_seconds))
                .bind(i64::from(result.avg_seconds_per_question))
                .bind(outcome_to_str(result.outcome))
                .bind(i64::from(result.engine_version))
                .bind(&result.created_at)
                .bind(&result.updated_at)
                .bind(&result.deleted_at),
            )
            .await?;

        Ok(result.clone())
    }

    async fn insert_attempts(&self, attempts: &[AttemptRecord]) -> Result<()> {
        for attempt in attempts {
            let stage_str = attempt.stage_id.to_string();
            self.executor
                .execute(
                    sqlx::query(
                        r#"
                        INSERT INTO attempt (
                            id, block_result_id, student_id, stage_id, origin, position,
                            prompt, expected_answer, given_answer, is_correct, elapsed_ms,
                            error_tag, created_at, updated_at, deleted_at
                        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                        "#,
                    )
                    .bind(&attempt.id)
                    .bind(&attempt.block_result_id)
                    .bind(&attempt.student_id)
                    .bind(&stage_str)
                    .bind(attempt.origin.as_str())
                    .bind(i64::from(attempt.position))
                    .bind(&attempt.prompt)
                    .bind(&attempt.expected_answer)
                    .bind(&attempt.given_answer)
                    .bind(if attempt.is_correct { 1_i64 } else { 0_i64 })
                    .bind(attempt.elapsed_ms.map(i64::from))
                    .bind(&attempt.error_tag)
                    .bind(&attempt.created_at)
                    .bind(&attempt.updated_at)
                    .bind(&attempt.deleted_at),
                )
                .await?;
        }
        Ok(())
    }

    async fn list_recent_blocks(
        &self,
        student_id: &str,
        track: Option<Track>,
        limit: u32,
    ) -> Result<Vec<BlockResultRecord>> {
        let clamped_limit = i64::from(limit.clamp(1, 200));
        let rows = match track {
            Some(tr) => {
                self.executor
                    .fetch_all(
                        sqlx::query(
                            r#"
                            SELECT id, student_id, track, stage_id, origin, session_id, worksheet_id,
                                   seed, question_count, correct_count, total_seconds,
                                   avg_seconds_per_question, outcome, engine_version,
                                   created_at, updated_at, deleted_at
                            FROM block_result
                            WHERE student_id = ? AND track = ? AND deleted_at IS NULL
                            ORDER BY created_at DESC, id DESC
                            LIMIT ?
                            "#,
                        )
                        .bind(student_id)
                        .bind(tr.as_str())
                        .bind(clamped_limit),
                    )
                    .await?
            }
            None => {
                self.executor
                    .fetch_all(
                        sqlx::query(
                            r#"
                            SELECT id, student_id, track, stage_id, origin, session_id, worksheet_id,
                                   seed, question_count, correct_count, total_seconds,
                                   avg_seconds_per_question, outcome, engine_version,
                                   created_at, updated_at, deleted_at
                            FROM block_result
                            WHERE student_id = ? AND deleted_at IS NULL
                            ORDER BY created_at DESC, id DESC
                            LIMIT ?
                            "#,
                        )
                        .bind(student_id)
                        .bind(clamped_limit),
                    )
                    .await?
            }
        };

        rows.into_iter().map(map_block_result_row).collect()
    }

    async fn list_all_by_student(&self, student_id: &str) -> Result<Vec<BlockResultRecord>> {
        let rows = self
            .executor
            .fetch_all(
                sqlx::query(
                    r#"
                    SELECT id, student_id, track, stage_id, origin, session_id, worksheet_id,
                           seed, question_count, correct_count, total_seconds,
                           avg_seconds_per_question, outcome, engine_version,
                           created_at, updated_at, deleted_at
                    FROM block_result
                    WHERE student_id = ? AND deleted_at IS NULL
                    ORDER BY created_at DESC, id DESC
                    "#,
                )
                .bind(student_id),
            )
            .await?;

        rows.into_iter().map(map_block_result_row).collect()
    }

    async fn list_attempts(&self, block_result_id: &str) -> Result<Vec<AttemptRecord>> {
        let rows = self
            .executor
            .fetch_all(
                sqlx::query(
                    r#"
                    SELECT id, block_result_id, student_id, stage_id, origin, position,
                           prompt, expected_answer, given_answer, is_correct, elapsed_ms,
                           error_tag, created_at, updated_at, deleted_at
                    FROM attempt
                    WHERE block_result_id = ? AND deleted_at IS NULL
                    ORDER BY position ASC
                    "#,
                )
                .bind(block_result_id),
            )
            .await?;

        rows.into_iter().map(map_attempt_row).collect()
    }

    async fn count_all(&self) -> Result<u64> {
        let row = self
            .executor
            .fetch_one(sqlx::query(
                r#"
                SELECT COUNT(*) AS cnt
                FROM block_result
                WHERE deleted_at IS NULL
                "#,
            ))
            .await?;
        let count: i64 = row.get("cnt");
        Ok(u64::try_from(count).unwrap_or(0))
    }
}

#[async_trait]
impl BackupStore for SqliteStore {
    async fn backup_to(&self, dest: &Path) -> Result<u64> {
        let SqliteExecutor::Pool(pool) = &self.executor else {
            return Err(CoreError::Internal(
                "Exportação de backup não pode ser executada dentro de uma transação.".to_string(),
            ));
        };
        export_sqlite_backup(pool, dest).await
    }

    async fn inspect_backup(&self, path: &Path) -> Result<BackupInfo> {
        inspect_sqlite_backup(path).await
    }

    async fn stage_restore(&self, source: &Path) -> Result<()> {
        let db_path = self.db_path.as_deref().ok_or_else(|| {
            CoreError::Internal(
                "Caminho do banco local não está configurado para restauração.".into(),
            )
        })?;
        // Garante que páginas pendentes no WAL sejam consolidadas no arquivo principal
        // para que `<db>.pre-restore` seja sempre uma cópia autocontida e íntegra.
        if let SqliteExecutor::Pool(pool) = &self.executor {
            let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);")
                .execute(pool)
                .await;
        }
        stage_pending_restore(source, db_path).await
    }

    async fn db_size_bytes(&self) -> Result<u64> {
        let Some(db_path) = self.db_path.as_deref() else {
            return Ok(0);
        };
        Ok(std::fs::metadata(db_path).map(|m| m.len()).unwrap_or(0))
    }

    async fn schema_version(&self) -> Result<i64> {
        let SqliteExecutor::Pool(pool) = &self.executor else {
            return Ok(CURRENT_MAX_MIGRATION);
        };
        query_schema_version(pool).await
    }
}

#[async_trait]
impl SessionStore for SqliteStore {
    async fn create(&self, session: &SessionRecord) -> Result<SessionRecord> {
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO session (
                        id, student_id, started_at, ended_at, origin,
                        created_at, updated_at, deleted_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(&session.id)
                .bind(&session.student_id)
                .bind(&session.started_at)
                .bind(&session.ended_at)
                .bind(session.origin.as_str())
                .bind(&session.created_at)
                .bind(&session.updated_at)
                .bind(&session.deleted_at),
            )
            .await?;

        Ok(session.clone())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>> {
        let row = self
            .executor
            .fetch_optional(
                sqlx::query(
                    r#"
                    SELECT id, student_id, started_at, ended_at, origin,
                           created_at, updated_at, deleted_at
                    FROM session
                    WHERE id = ? AND deleted_at IS NULL
                    LIMIT 1
                    "#,
                )
                .bind(id),
            )
            .await?;

        match row {
            Some(r) => Ok(Some(map_session_row(r)?)),
            None => Ok(None),
        }
    }

    async fn list_by_student(&self, student_id: &str) -> Result<Vec<SessionRecord>> {
        let rows = self
            .executor
            .fetch_all(
                sqlx::query(
                    r#"
                    SELECT id, student_id, started_at, ended_at, origin,
                           created_at, updated_at, deleted_at
                    FROM session
                    WHERE student_id = ? AND deleted_at IS NULL
                    ORDER BY started_at DESC, id DESC
                    "#,
                )
                .bind(student_id),
            )
            .await?;

        rows.into_iter().map(map_session_row).collect()
    }

    async fn update_ended_at(
        &self,
        id: &str,
        ended_at: &str,
        updated_at: &str,
    ) -> Result<SessionRecord> {
        let res = self
            .executor
            .execute(
                sqlx::query(
                    r#"
                    UPDATE session
                    SET ended_at = ?, updated_at = ?
                    WHERE id = ? AND deleted_at IS NULL
                    "#,
                )
                .bind(ended_at)
                .bind(updated_at)
                .bind(id),
            )
            .await?;

        if res.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!("Sessão {id}")));
        }

        SessionStore::find_by_id(self, id)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Sessão {id}")))
    }

    async fn update_ended_at_and_origin(
        &self,
        id: &str,
        ended_at: &str,
        origin: SessionOrigin,
        updated_at: &str,
    ) -> Result<SessionRecord> {
        let res = self
            .executor
            .execute(
                sqlx::query(
                    r#"
                    UPDATE session
                    SET ended_at = ?, origin = ?, updated_at = ?
                    WHERE id = ? AND deleted_at IS NULL
                    "#,
                )
                .bind(ended_at)
                .bind(origin.as_str())
                .bind(updated_at)
                .bind(id),
            )
            .await?;

        if res.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!("Sessão {id}")));
        }

        SessionStore::find_by_id(self, id)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Sessão {id}")))
    }
}

#[async_trait]
impl WorksheetStore for SqliteStore {
    async fn insert(&self, worksheet: &WorksheetRecord) -> Result<WorksheetRecord> {
        let stage_str = worksheet.stage_id.as_ref().map(ToString::to_string);
        self.executor
            .execute(
                sqlx::query(
                    r#"
                    INSERT INTO worksheet (
                        id, short_code, student_id, track, stage_id, kind, question_count,
                        seed, engine_version, items_json, status, printed_count,
                        graded_at, total_seconds, created_at, updated_at, deleted_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(&worksheet.id)
                .bind(&worksheet.short_code)
                .bind(&worksheet.student_id)
                .bind(worksheet.track.as_str())
                .bind(&stage_str)
                .bind(worksheet.kind.as_str())
                .bind(i64::from(worksheet.question_count))
                .bind(&worksheet.seed)
                .bind(i64::from(worksheet.engine_version))
                .bind(&worksheet.items_json)
                .bind(worksheet.status.as_str())
                .bind(i64::from(worksheet.printed_count))
                .bind(&worksheet.graded_at)
                .bind(worksheet.total_seconds.map(i64::from))
                .bind(&worksheet.created_at)
                .bind(&worksheet.updated_at)
                .bind(&worksheet.deleted_at),
            )
            .await?;

        Ok(worksheet.clone())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<WorksheetRecord>> {
        let row = self
            .executor
            .fetch_optional(
                sqlx::query(
                    r#"
                    SELECT id, short_code, student_id, track, stage_id, kind, question_count,
                           seed, engine_version, items_json, status, printed_count,
                           graded_at, total_seconds, created_at, updated_at, deleted_at
                    FROM worksheet
                    WHERE id = ? AND deleted_at IS NULL
                    LIMIT 1
                    "#,
                )
                .bind(id),
            )
            .await?;

        match row {
            Some(r) => Ok(Some(map_worksheet_row(r)?)),
            None => Ok(None),
        }
    }

    async fn list_by_student(
        &self,
        student_id: &str,
        status: Option<WorksheetStatus>,
    ) -> Result<Vec<WorksheetRecord>> {
        let rows = match status {
            Some(st) => {
                self.executor
                    .fetch_all(
                        sqlx::query(
                            r#"
                            SELECT id, short_code, student_id, track, stage_id, kind, question_count,
                                   seed, engine_version, items_json, status, printed_count,
                                   graded_at, total_seconds, created_at, updated_at, deleted_at
                            FROM worksheet
                            WHERE student_id = ? AND status = ? AND deleted_at IS NULL
                            ORDER BY created_at DESC, id DESC
                            "#,
                        )
                        .bind(student_id)
                        .bind(st.as_str()),
                    )
                    .await?
            }
            None => {
                self.executor
                    .fetch_all(
                        sqlx::query(
                            r#"
                            SELECT id, short_code, student_id, track, stage_id, kind, question_count,
                                   seed, engine_version, items_json, status, printed_count,
                                   graded_at, total_seconds, created_at, updated_at, deleted_at
                            FROM worksheet
                            WHERE student_id = ? AND deleted_at IS NULL
                            ORDER BY created_at DESC, id DESC
                            "#,
                        )
                        .bind(student_id),
                    )
                    .await?
            }
        };

        rows.into_iter().map(map_worksheet_row).collect()
    }

    async fn mark_graded(
        &self,
        id: &str,
        graded_at: &str,
        total_seconds: Option<u32>,
        updated_at: &str,
    ) -> Result<WorksheetRecord> {
        let res = self
            .executor
            .execute(
                sqlx::query(
                    r#"
                    UPDATE worksheet
                    SET status = 'graded', graded_at = ?, total_seconds = ?, updated_at = ?
                    WHERE id = ? AND status = 'pending' AND deleted_at IS NULL
                    "#,
                )
                .bind(graded_at)
                .bind(total_seconds.map(i64::from))
                .bind(updated_at)
                .bind(id),
            )
            .await?;

        if res.rows_affected() == 0 {
            return Err(CoreError::Conflict(format!(
                "Folha {id} não está pendente ou não existe."
            )));
        }

        WorksheetStore::find_by_id(self, id)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Folha {id}")))
    }

    async fn increment_printed_count(&self, id: &str, updated_at: &str) -> Result<WorksheetRecord> {
        let res = self
            .executor
            .execute(
                sqlx::query(
                    r#"
                    UPDATE worksheet
                    SET printed_count = printed_count + 1, updated_at = ?
                    WHERE id = ? AND deleted_at IS NULL
                    "#,
                )
                .bind(updated_at)
                .bind(id),
            )
            .await?;

        if res.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!("Folha {id}")));
        }

        WorksheetStore::find_by_id(self, id)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Folha {id}")))
    }

    async fn next_short_number(&self) -> Result<u64> {
        // Inclui registros com soft-delete (Regra 3b: maior número existente + 1)
        let row = self
            .executor
            .fetch_one(sqlx::query(
                r#"
                SELECT COALESCE(MAX(CAST(SUBSTR(short_code, 3) AS INTEGER)), 0) AS max_num
                FROM worksheet
                WHERE short_code LIKE 'F-%'
                "#,
            ))
            .await?;

        let max_num: i64 = row.get("max_num");
        let next = u64::try_from(max_num).unwrap_or(0).saturating_add(1);
        Ok(next)
    }

    async fn soft_delete(&self, id: &str, deleted_at: &str) -> Result<()> {
        let res = self
            .executor
            .execute(
                sqlx::query(
                    r#"
                    UPDATE worksheet
                    SET deleted_at = ?, updated_at = ?
                    WHERE id = ? AND deleted_at IS NULL
                    "#,
                )
                .bind(deleted_at)
                .bind(deleted_at)
                .bind(id),
            )
            .await?;

        if res.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!("Folha {id}")));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sqlite_passes_generic_store_contract_suite() {
        degrau_core::testing::run_store_contract_suite(|| async {
            let pool = init_memory_db().await.expect("init_memory_db");
            SqliteStore::new(pool).into_bundle()
        })
        .await;
    }

    #[tokio::test]
    async fn sqlite_file_db_enables_wal_and_foreign_keys() {
        let temp_dir = std::env::temp_dir().join(format!("degrau_wal_test_{}", Uuid::now_v7()));
        std::fs::create_dir_all(&temp_dir).expect("create temp dir");
        let db_path = temp_dir.join("degrau.db");

        let pool = init_db(&db_path).await.expect("init_db");

        let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode;")
            .fetch_one(&pool)
            .await
            .expect("pragma journal_mode");
        assert_eq!(journal_mode.to_lowercase(), "wal");

        let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys;")
            .fetch_one(&pool)
            .await
            .expect("pragma foreign_keys");
        assert_eq!(fk, 1);

        pool.close().await;
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
