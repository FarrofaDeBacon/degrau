pub mod domain;
pub mod engine;
pub mod error;
pub mod services;
pub mod store;

#[cfg(any(test, feature = "test-utils"))]
pub mod testing;

pub use domain::{
    AppStatus, AuditLogEntry, CreateAuditLogInput, CreateStudentInput, Setting, Student,
    UpdateStudentInput,
};
pub use engine::{check_answer, generate_block, Answer, Question, StageId, Track, ENGINE_VERSION};
pub use error::{CoreError, Result};
pub use services::{CoreServices, SETTING_THEME_PREFERENCE};
pub use store::{
    run_in_tx, AuditStore, SettingStore, StoreBundle, StudentStore, TransactionManager,
    TransactionPolicy, TxStoreBundle,
};
