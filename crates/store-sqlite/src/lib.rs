use async_trait::async_trait;
use chrono::Utc;
use degrau_core::{
    AuditLogEntry, AuditStore, CoreError, CreateAuditLogInput, Result, Setting, SettingStore,
    StoreBundle, Student, StudentStore, TransactionManager, TxStoreBundle,
};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Pool, Row, Sqlite};
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

pub use sqlx;
pub type DbPool = Pool<Sqlite>;
pub const CURRENT_MAX_MIGRATION: i64 = 1;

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

/// Inicializa o banco de dados SQLite em arquivo com WAL e `foreign_keys = ON`.
pub async fn init_db(db_path: &Path) -> Result<DbPool> {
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
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .map_err(|e| CoreError::Migration(e.to_string()))?;
    Ok(())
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
        };
        let arc = Arc::new(store);
        Ok(Box::new(SqliteTxStoreBundle {
            tx: tx_mutex,
            students: arc.clone(),
            settings: arc.clone(),
            audit: arc,
        }))
    }
}

pub struct SqliteTxStoreBundle {
    pub(crate) tx: Arc<tokio::sync::Mutex<Option<sqlx::Transaction<'static, Sqlite>>>>,
    pub students: Arc<dyn StudentStore>,
    pub settings: Arc<dyn SettingStore>,
    pub audit: Arc<dyn AuditStore>,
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
}

impl SqliteStore {
    pub fn new(pool: DbPool) -> Self {
        Self {
            executor: SqliteExecutor::Pool(pool),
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
            audit: arc,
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

        self.find_by_id(&student.id)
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
