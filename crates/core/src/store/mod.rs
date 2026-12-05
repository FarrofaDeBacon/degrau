use crate::domain::{
    AttemptRecord, AttemptReportRow, AuditLogEntry, BackupInfo, BlockHistoryRow, BlockResultRecord,
    CreateAuditLogInput, PanelStudent, SessionOrigin, SessionRecord, Setting, Student,
    StudentProgressRecord, WorksheetRecord, WorksheetStatus,
};
use crate::engine::Track;
use crate::error::{CoreError, Result};
use async_trait::async_trait;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

#[async_trait]
pub trait StudentStore: Send + Sync {
    async fn list(&self, include_inactive: bool) -> Result<Vec<Student>>;
    async fn count_active(&self) -> Result<u64>;
    async fn find_by_id(&self, id: &str) -> Result<Option<Student>>;
    async fn find_by_name(&self, name: &str) -> Result<Option<Student>>;
    async fn create(&self, student: &Student) -> Result<Student>;
    async fn update(&self, student: &Student) -> Result<Student>;
    async fn soft_delete(&self, id: &str, deleted_at: &str) -> Result<()>;
}

#[async_trait]
pub trait SettingStore: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<Setting>>;
    async fn set(&self, setting: &Setting) -> Result<Setting>;
    async fn delete(&self, key: &str) -> Result<()>;
    async fn list(&self) -> Result<Vec<Setting>>;
}

#[async_trait]
pub trait AuditStore: Send + Sync {
    async fn record(&self, entry: &CreateAuditLogInput) -> Result<AuditLogEntry>;
    async fn list_recent(&self, limit: u32) -> Result<Vec<AuditLogEntry>>;
}

#[async_trait]
pub trait ProgressStore: Send + Sync {
    async fn get_by_student_and_track(
        &self,
        student_id: &str,
        track: Track,
    ) -> Result<Option<StudentProgressRecord>>;
    async fn list_by_student(&self, student_id: &str) -> Result<Vec<StudentProgressRecord>>;
    async fn upsert(&self, record: &StudentProgressRecord) -> Result<StudentProgressRecord>;
}

#[async_trait]
pub trait BlockStore: Send + Sync {
    async fn insert_block_result(&self, result: &BlockResultRecord) -> Result<BlockResultRecord>;
    async fn insert_attempts(&self, attempts: &[AttemptRecord]) -> Result<()>;
    async fn list_recent_blocks(
        &self,
        student_id: &str,
        track: Option<Track>,
        limit: u32,
    ) -> Result<Vec<BlockResultRecord>>;
    async fn list_all_by_student(&self, student_id: &str) -> Result<Vec<BlockResultRecord>>;
    async fn list_attempts(&self, block_result_id: &str) -> Result<Vec<AttemptRecord>>;
    async fn count_all(&self) -> Result<u64>;
}

#[async_trait]
pub trait BackupStore: Send + Sync {
    async fn backup_to(&self, dest: &Path) -> Result<u64>;
    async fn inspect_backup(&self, path: &Path) -> Result<BackupInfo>;
    async fn stage_restore(&self, source: &Path) -> Result<()>;
    async fn db_size_bytes(&self) -> Result<u64>;
    async fn schema_version(&self) -> Result<i64>;
}

#[async_trait]
pub trait ReportStore: Send + Sync {
    async fn list_all_students_including_archived(&self) -> Result<Vec<PanelStudent>>;
    async fn find_student_including_archived(
        &self,
        student_id: &str,
    ) -> Result<Option<PanelStudent>>;
    async fn list_blocks_in_utc_window(
        &self,
        student_id: &str,
        start_utc_iso: &str,
        end_utc_iso: &str,
    ) -> Result<Vec<BlockResultRecord>>;
    async fn list_attempts_in_utc_window(
        &self,
        student_id: &str,
        start_utc_iso: &str,
        end_utc_iso: &str,
    ) -> Result<Vec<AttemptReportRow>>;
    async fn count_blocks_by_student(&self, student_id: &str) -> Result<u64>;
    async fn list_block_history_page(
        &self,
        student_id: &str,
        limit: u32,
        offset: u64,
    ) -> Result<Vec<BlockHistoryRow>>;
    async fn find_block_by_id(&self, block_result_id: &str) -> Result<Option<BlockResultRecord>>;

    /// Conta folhas não excluídas por status: `(pending_count, graded_count)`.
    async fn count_worksheets_by_status(&self) -> Result<(u64, u64)>;
}

#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn create(&self, session: &SessionRecord) -> Result<SessionRecord>;
    async fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>>;
    async fn list_by_student(&self, student_id: &str) -> Result<Vec<SessionRecord>>;
    async fn update_ended_at(
        &self,
        id: &str,
        ended_at: &str,
        updated_at: &str,
    ) -> Result<SessionRecord>;
    async fn update_ended_at_and_origin(
        &self,
        id: &str,
        ended_at: &str,
        origin: SessionOrigin,
        updated_at: &str,
    ) -> Result<SessionRecord>;
}

#[async_trait]
pub trait WorksheetStore: Send + Sync {
    async fn insert(&self, worksheet: &WorksheetRecord) -> Result<WorksheetRecord>;
    async fn find_by_id(&self, id: &str) -> Result<Option<WorksheetRecord>>;
    async fn list_by_student(
        &self,
        student_id: &str,
        status: Option<WorksheetStatus>,
    ) -> Result<Vec<WorksheetRecord>>;
    async fn mark_graded(
        &self,
        id: &str,
        graded_at: &str,
        total_seconds: Option<u32>,
        updated_at: &str,
    ) -> Result<WorksheetRecord>;
    async fn increment_printed_count(&self, id: &str, updated_at: &str) -> Result<WorksheetRecord>;
    async fn next_short_number(&self) -> Result<u64>;
    async fn soft_delete(&self, id: &str, deleted_at: &str) -> Result<()>;
}

#[async_trait]
pub trait TxStoreBundle: Send + Sync {
    fn students(&self) -> &dyn StudentStore;
    fn settings(&self) -> &dyn SettingStore;
    fn audit(&self) -> &dyn AuditStore;
    fn progress(&self) -> &dyn ProgressStore;
    fn blocks(&self) -> &dyn BlockStore;
    fn sessions(&self) -> &dyn SessionStore;
    fn worksheets(&self) -> &dyn WorksheetStore;

    async fn commit(self: Box<Self>) -> Result<()>;
    async fn rollback(self: Box<Self>) -> Result<()>;
}

#[async_trait]
pub trait TransactionManager: Send + Sync {
    async fn begin_transaction(&self) -> Result<Box<dyn TxStoreBundle>>;
}

#[derive(Clone)]
pub struct StoreBundle {
    pub students: Arc<dyn StudentStore>,
    pub settings: Arc<dyn SettingStore>,
    pub audit: Arc<dyn AuditStore>,
    pub progress: Arc<dyn ProgressStore>,
    pub blocks: Arc<dyn BlockStore>,
    pub sessions: Arc<dyn SessionStore>,
    pub worksheets: Arc<dyn WorksheetStore>,
    pub backup: Option<Arc<dyn BackupStore>>,
    pub reports: Option<Arc<dyn ReportStore>>,
    pub tx_manager: Option<Arc<dyn TransactionManager>>,
}

#[derive(Debug, Clone, Copy)]
pub struct TransactionPolicy {
    pub max_retries: u32,
    pub base_backoff_ms: u64,
}

impl Default for TransactionPolicy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            base_backoff_ms: 25,
        }
    }
}

pub async fn run_in_tx<T, F>(
    tx_manager: &dyn TransactionManager,
    policy: &TransactionPolicy,
    mut op: F,
) -> Result<T>
where
    F: for<'a> FnMut(&'a dyn TxStoreBundle) -> Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>,
{
    let mut attempt: u32 = 0;
    loop {
        let tx = match tx_manager.begin_transaction().await {
            Ok(tx) => tx,
            Err(CoreError::TransientConflict(msg)) if attempt < policy.max_retries => {
                attempt += 1;
                let backoff = policy.base_backoff_ms.saturating_mul(u64::from(attempt));
                tracing::warn!(
                    attempt,
                    backoff_ms = backoff,
                    reason = %msg,
                    "Conflito transiente ao iniciar transação; tentando novamente"
                );
                tokio::time::sleep(Duration::from_millis(backoff)).await;
                continue;
            }
            Err(err) => return Err(err),
        };

        let outcome = op(tx.as_ref()).await;
        match outcome {
            Ok(value) => match tx.commit().await {
                Ok(()) => return Ok(value),
                Err(CoreError::TransientConflict(msg)) if attempt < policy.max_retries => {
                    attempt += 1;
                    let backoff = policy.base_backoff_ms.saturating_mul(u64::from(attempt));
                    tracing::warn!(
                        attempt,
                        backoff_ms = backoff,
                        reason = %msg,
                        "Conflito transiente ao confirmar transação; tentando novamente"
                    );
                    tokio::time::sleep(Duration::from_millis(backoff)).await;
                }
                Err(err) => return Err(err),
            },
            Err(CoreError::TransientConflict(msg)) if attempt < policy.max_retries => {
                let _ = tx.rollback().await;
                attempt += 1;
                let backoff = policy.base_backoff_ms.saturating_mul(u64::from(attempt));
                tracing::warn!(
                    attempt,
                    backoff_ms = backoff,
                    reason = %msg,
                    "Conflito transiente durante transação; executando rollback e nova tentativa"
                );
                tokio::time::sleep(Duration::from_millis(backoff)).await;
            }
            Err(err) => {
                let _ = tx.rollback().await;
                return Err(err);
            }
        }
    }
}
