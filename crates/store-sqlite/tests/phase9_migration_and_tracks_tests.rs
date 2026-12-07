use degrau_core::{
    track_catalog, BackupValidationReason, BlockOrigin, CoreServices, CreateStudentInput,
    FixedClock, FixedSeedSource, GradeSubmission, Outcome, Prerequisite, ProgressState,
    QuestionLayout, StageId, StudentProgressRecord, SubmittedAnswerInput, Track, TrackUnlockReason,
    WorksheetKind, WorksheetStatus,
};
use degrau_store_sqlite::{
    apply_pending_restore, init_db, inspect_sqlite_backup_with_max_version, pre_migration_path,
    stage_pending_restore, SqliteStore, CURRENT_MAX_MIGRATION, EMBEDDED_MIGRATOR,
};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Executor, Row};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

const TZ_SP: i32 = -180;
const BASE_UNIX: i64 = 1_764_850_000;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("degrau_p9_{prefix}_{}", Uuid::now_v7()));
        std::fs::create_dir_all(&path).expect("criar diretório temporário");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

async fn setup_services_in_dir(dir: &Path) -> (CoreServices, sqlx::SqlitePool, PathBuf) {
    let db_path = dir.join("degrau.db");
    let pool = init_db(&db_path).await.expect("init_db");
    let store = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
    let services = CoreServices::with_seed_and_clock(
        store,
        Arc::new(FixedSeedSource::stepping(77)),
        Arc::new(FixedClock::new(BASE_UNIX)),
    );
    (services, pool, db_path)
}

/// Constrói um banco v3 autêntico rodando apenas as migrações congeladas 0001..=0003
/// com dados sintéticos cobrindo todas as tabelas do esquema.
async fn create_synthetic_v3_database(db_path: &Path) {
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display()))
        .expect("sqlite opts")
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await
        .expect("connect v3");

    pool.execute(
        "CREATE TABLE IF NOT EXISTS _sqlx_migrations (
            version BIGINT PRIMARY KEY,
            description TEXT NOT NULL,
            installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            success BOOLEAN NOT NULL,
            checksum BLOB NOT NULL,
            execution_time BIGINT NOT NULL
        );",
    )
    .await
    .expect("create _sqlx_migrations");

    for mig in EMBEDDED_MIGRATOR.iter().filter(|m| m.version <= 3) {
        pool.execute(mig.sql.as_ref())
            .await
            .unwrap_or_else(|e| panic!("Falha ao aplicar migração {}: {e}", mig.version));
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
             VALUES (?, ?, 1, ?, 1)",
        )
        .bind(mig.version)
        .bind(mig.description.as_ref())
        .bind(mig.checksum.as_ref())
        .execute(&pool)
        .await
        .expect("record v3 migration");
    }

    // Popula dados sintéticos realistas em TODAS as tabelas
    let ts = "2026-12-01T12:00:00Z";
    sqlx::query(
        "INSERT INTO student (id, name, birth_year, active, created_at, updated_at, deleted_at)
         VALUES
           ('stu-1', 'Lucas', 2016, 1, ?, ?, NULL),
           ('stu-2', 'Maria', 2015, 0, ?, ?, '2026-12-02T10:00:00Z')",
    )
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert students");

    sqlx::query(
        "INSERT INTO student_progress (id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at)
         VALUES
           ('prog-1', 'stu-1', 'addition', 'addition.03', 2, 0, 1, ?, ?, NULL),
           ('prog-2', 'stu-1', 'multiplication', 'multiplication.05', 1, 0, 0, ?, ?, NULL),
           ('prog-3', 'stu-1', 'division', 'division.02', 0, 0, 0, ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert student_progress");

    sqlx::query(
        "INSERT INTO session (id, student_id, started_at, ended_at, origin, created_at, updated_at, deleted_at)
         VALUES ('sess-1', 'stu-1', ?, ?, 'screen', ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert session");

    let legacy_snapshot = r#"{"engine_version":1,"stage_id":"addition.01","items":[{"position":1,"stage_id":"addition.01","prompt":"2 + 1","answer":{"kind":"integer","value":3},"error_tags":[]},{"position":2,"stage_id":"addition.01","prompt":"1 + 3","answer":{"kind":"integer","value":4},"error_tags":[]}]}"#;
    sqlx::query(
        "INSERT INTO worksheet (id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at)
         VALUES
           ('ws-1', 'F-0001', 'stu-1', 'addition', 'addition.01', 'practice', 2, '42', 1, ?, 'pending', 1, NULL, NULL, ?, ?, NULL),
           ('ws-2', 'F-0002', 'stu-1', 'subtraction', NULL, 'placement', 2, '99', 1, ?, 'graded', 1, ?, 120, ?, ?, NULL)",
    )
    .bind(legacy_snapshot)
    .bind(ts)
    .bind(ts)
    .bind(legacy_snapshot)
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert worksheets");

    sqlx::query(
        "INSERT INTO block_result (id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at)
         VALUES ('blk-1', 'stu-1', 'addition', 'addition.02', 'screen', 'sess-1', NULL, '101', 20, 19, 100, 5, 'advance', 1, ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert block_result");

    sqlx::query(
        "INSERT INTO attempt (id, block_result_id, student_id, stage_id, origin, position, prompt, expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at, deleted_at)
         VALUES
           ('att-1', 'blk-1', 'stu-1', 'addition.02', 'screen', 1, '3 + 4', '7', '7', 1, 2500, NULL, ?, ?, NULL),
           ('att-2', 'blk-1', 'stu-1', 'addition.02', 'screen', 2, '5 + 4', '9', '8', 0, 4100, NULL, ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert attempts");

    sqlx::query(
        "INSERT INTO setting (id, setting_key, setting_value, created_at, updated_at)
         VALUES ('set-1', 'student_pace:stu-1', '150', ?, ?)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert setting");

    sqlx::query(
        "INSERT INTO audit_log (id, action, entity, entity_id, created_at, updated_at, deleted_at)
         VALUES ('aud-1', 'student.created', 'student', 'stu-1', ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert audit_log");

    pool.close().await;
}

async fn dump_table_rows(pool: &sqlx::SqlitePool, table: &str, cols: &str) -> Vec<String> {
    let sql = format!("SELECT {cols} FROM {table} ORDER BY id ASC");
    let rows = sqlx::query(&sql)
        .fetch_all(pool)
        .await
        .unwrap_or_else(|e| panic!("Falha ao consultar {table}: {e}"));
    rows.into_iter()
        .map(|row| {
            let count = row.len();
            let mut fields = Vec::with_capacity(count);
            for i in 0..count {
                let val: Option<String> = row
                    .try_get::<Option<String>, _>(i)
                    .or_else(|_| {
                        row.try_get::<Option<i64>, _>(i)
                            .map(|v| v.map(|n| n.to_string()))
                    })
                    .unwrap_or(None);
                fields.push(val.unwrap_or_else(|| "<NULL>".to_string()));
            }
            fields.join("|")
        })
        .collect()
}

#[tokio::test]
async fn migration_0004_synthetic_v3_upgrade_preserves_data_indexes_fks_and_backup_interop() {
    let guard = TempDirGuard::new("mig0004");
    let db_path = guard.path().join("degrau.db");
    create_synthetic_v3_database(&db_path).await;

    // Captura snapshot linha a linha ANTES da migração e guarda cópia v3 para teste de restauração
    let backup_v3_path = guard.path().join("backup-v3.db");
    std::fs::copy(&db_path, &backup_v3_path).expect("copy backup v3");

    let pre_pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display()))
                .expect("opts")
                .read_only(true),
        )
        .await
        .expect("open pre");

    let pre_students = dump_table_rows(
        &pre_pool,
        "student",
        "id, name, birth_year, active, created_at, updated_at, deleted_at",
    )
    .await;
    let pre_progress = dump_table_rows(&pre_pool, "student_progress", "id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at").await;
    let pre_sessions = dump_table_rows(
        &pre_pool,
        "session",
        "id, student_id, started_at, ended_at, origin, created_at, updated_at, deleted_at",
    )
    .await;
    let pre_blocks = dump_table_rows(&pre_pool, "block_result", "id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at").await;
    let pre_attempts = dump_table_rows(&pre_pool, "attempt", "id, block_result_id, student_id, stage_id, origin, position, prompt, expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at, deleted_at").await;
    let pre_worksheets = dump_table_rows(&pre_pool, "worksheet", "id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at").await;
    let pre_settings = dump_table_rows(
        &pre_pool,
        "setting",
        "id, setting_key, setting_value, created_at, updated_at",
    )
    .await;
    let pre_audit = dump_table_rows(
        &pre_pool,
        "audit_log",
        "id, action, entity, entity_id, created_at, updated_at, deleted_at",
    )
    .await;

    let pre_indexes: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT name, tbl_name, sql FROM sqlite_master
         WHERE type = 'index' AND tbl_name IN ('student_progress', 'block_result', 'worksheet') AND sql IS NOT NULL
         ORDER BY name ASC",
    )
    .fetch_all(&pre_pool)
    .await
    .expect("pre indexes");
    pre_pool.close().await;

    // Executa o caminho de produção do migrador (init_db) com foreign_keys ON
    let pool = init_db(&db_path).await.expect("init_db v3 -> v4");

    // 1. Cópia pré-migração permanente criada automaticamente com esquema v3
    let pre_copy = pre_migration_path(&db_path, 3);
    assert!(
        pre_copy.exists(),
        "Cópia pré-migração {} deveria existir",
        pre_copy.display()
    );
    let pre_copy_info = inspect_sqlite_backup_with_max_version(&pre_copy, 3)
        .await
        .expect("cópia pré-migração deve ser SQLite v3 íntegro");
    assert_eq!(pre_copy_info.schema_version, 3);

    // 2. Integridade, FKs ON e schema_version == 4
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&pool)
        .await
        .expect("integrity_check");
    assert_eq!(integrity.to_lowercase(), "ok");

    let fk_enabled: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(&pool)
        .await
        .expect("pragma foreign_keys");
    assert_eq!(fk_enabled, 1);

    let fk_violations = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .expect("foreign_key_check");
    assert!(
        fk_violations.is_empty(),
        "foreign_key_check encontrou violações: {}",
        fk_violations.len()
    );

    let max_mig: i64 =
        sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations WHERE success = 1")
            .fetch_one(&pool)
            .await
            .expect("max migration");
    assert_eq!(max_mig, CURRENT_MAX_MIGRATION);
    assert_eq!(max_mig, 4);

    // 3. Igualdade linha a linha de TODOS os dados pré-existentes
    assert_eq!(
        dump_table_rows(
            &pool,
            "student",
            "id, name, birth_year, active, created_at, updated_at, deleted_at"
        )
        .await,
        pre_students
    );
    assert_eq!(dump_table_rows(&pool, "student_progress", "id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at").await, pre_progress);
    assert_eq!(
        dump_table_rows(
            &pool,
            "session",
            "id, student_id, started_at, ended_at, origin, created_at, updated_at, deleted_at"
        )
        .await,
        pre_sessions
    );
    assert_eq!(dump_table_rows(&pool, "block_result", "id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at").await, pre_blocks);
    assert_eq!(dump_table_rows(&pool, "attempt", "id, block_result_id, student_id, stage_id, origin, position, prompt, expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at, deleted_at").await, pre_attempts);
    assert_eq!(dump_table_rows(&pool, "worksheet", "id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at").await, pre_worksheets);
    assert_eq!(
        dump_table_rows(
            &pool,
            "setting",
            "id, setting_key, setting_value, created_at, updated_at"
        )
        .await,
        pre_settings
    );
    assert_eq!(
        dump_table_rows(
            &pool,
            "audit_log",
            "id, action, entity, entity_id, created_at, updated_at, deleted_at"
        )
        .await,
        pre_audit
    );

    // 4. Índices recriados idênticos em sqlite_master (incluindo únicos parciais WHERE deleted_at IS NULL)
    let post_indexes: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT name, tbl_name, sql FROM sqlite_master
         WHERE type = 'index' AND tbl_name IN ('student_progress', 'block_result', 'worksheet') AND sql IS NOT NULL
         ORDER BY name ASC",
    )
    .fetch_all(&pool)
    .await
    .expect("post indexes");
    assert_eq!(post_indexes.len(), pre_indexes.len());
    for ((pre_name, pre_tbl, _), (post_name, post_tbl, post_sql)) in
        pre_indexes.iter().zip(post_indexes.iter())
    {
        assert_eq!(post_name, pre_name);
        assert_eq!(post_tbl, pre_tbl);
        if post_name == "idx_student_progress_unique_active"
            || post_name == "idx_worksheet_short_code_active"
        {
            let sql_str = post_sql.as_deref().unwrap_or("");
            assert!(
                sql_str.contains("UNIQUE") && sql_str.contains("WHERE deleted_at IS NULL"),
                "Índice parcial único deve ser preservado: {sql_str}"
            );
        }
    }

    // 5. Trilha 'factors' aceita nas 3 tabelas reconstruídas
    let ts = "2026-12-05T12:00:00Z";
    sqlx::query(
        "INSERT INTO student_progress (id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at)
         VALUES ('prog-f', 'stu-1', 'factors', 'factors.01', 0, 0, 0, ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert factors into student_progress");

    sqlx::query(
        "INSERT INTO block_result (id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at)
         VALUES ('blk-f', 'stu-1', 'factors', 'factors.01', 'screen', 'sess-1', NULL, '202', 20, 20, 90, 4, 'advance', 2, ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert factors into block_result");

    sqlx::query(
        "INSERT INTO worksheet (id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at)
         VALUES ('ws-f', 'F-0003', 'stu-1', 'factors', 'factors.01', 'practice', 20, '303', 2, '{}', 'pending', 0, NULL, NULL, ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert factors into worksheet");

    // 6. Track vazia ou só espaços é rejeitada pelo CHECK nas 3 tabelas
    for bad_track in ["", "   "] {
        assert!(
            sqlx::query(
                "INSERT INTO student_progress (id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at)
                 VALUES (?, 'stu-1', ?, 'addition.01', 0, 0, 0, ?, ?, NULL)"
            )
            .bind(Uuid::now_v7().to_string())
            .bind(bad_track)
            .bind(ts)
            .bind(ts)
            .execute(&pool)
            .await
            .is_err(),
            "student_progress deve rejeitar track='{bad_track}'"
        );
        assert!(
            sqlx::query(
                "INSERT INTO block_result (id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at)
                 VALUES (?, 'stu-1', ?, 'addition.01', 'screen', NULL, NULL, '1', 20, 18, 100, 5, 'advance', 2, ?, ?, NULL)"
            )
            .bind(Uuid::now_v7().to_string())
            .bind(bad_track)
            .bind(ts)
            .bind(ts)
            .execute(&pool)
            .await
            .is_err(),
            "block_result deve rejeitar track='{bad_track}'"
        );
        assert!(
            sqlx::query(
                "INSERT INTO worksheet (id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at)
                 VALUES (?, ?, 'stu-1', ?, 'addition.01', 'practice', 20, '1', 2, '{}', 'pending', 0, NULL, NULL, ?, ?, NULL)"
            )
            .bind(Uuid::now_v7().to_string())
            .bind(format!("F-99{}", bad_track.len()))
            .bind(bad_track)
            .bind(ts)
            .bind(ts)
            .execute(&pool)
            .await
            .is_err(),
            "worksheet deve rejeitar track='{bad_track}'"
        );
    }

    // 7. FK attempt.block_result_id -> block_result(id) continua imposta após DROP/RENAME
    let orphan_attempt = sqlx::query(
        "INSERT INTO attempt (id, block_result_id, student_id, stage_id, origin, position, prompt, expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at, deleted_at)
         VALUES ('att-orphan', 'blk-inexistente', 'stu-1', 'addition.02', 'screen', 1, '1 + 1', '2', '2', 1, 1000, NULL, ?, ?, NULL)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await;
    assert!(
        orphan_attempt.is_err(),
        "attempt com block_result_id inexistente DEVE ser rejeitado por FK"
    );

    // 8. Backup v4 é rejeitado por app mais antigo (max_supported = 3) com NewerThanApp
    let backup_v4_path = guard.path().join("backup-v4.db");
    degrau_store_sqlite::export_sqlite_backup(&pool, &backup_v4_path)
        .await
        .expect("export v4 backup");
    let rejected = inspect_sqlite_backup_with_max_version(&backup_v4_path, 3).await;
    assert_eq!(
        rejected.unwrap_err().backup_validation_reason(),
        Some(BackupValidationReason::NewerThanApp),
        "Backup v4 deve ser rejeitado por versão que suporta até v3 com NewerThanApp"
    );
    pool.close().await;

    // 9. Backup v3 restaura e migra automaticamente para v4 no app atual
    let restore_dir = TempDirGuard::new("restore_v3");
    let restored_db = restore_dir.path().join("degrau.db");
    let initial_pool = init_db(&restored_db).await.expect("init target");
    initial_pool.close().await;

    stage_pending_restore(&backup_v3_path, &restored_db)
        .await
        .expect("stage v3 backup");
    let outcome = apply_pending_restore(&restored_db)
        .await
        .expect("apply v3 restore");
    assert_eq!(outcome, degrau_core::RestoreOutcome::Applied);

    let migrated_pool = init_db(&restored_db)
        .await
        .expect("migrate restored v3 to v4");
    let restored_max: i64 =
        sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations WHERE success = 1")
            .fetch_one(&migrated_pool)
            .await
            .expect("restored max");
    assert_eq!(restored_max, 4);
    assert_eq!(
        dump_table_rows(
            &migrated_pool,
            "student",
            "id, name, birth_year, active, created_at, updated_at, deleted_at"
        )
        .await,
        pre_students
    );
    migrated_pool.close().await;
}

#[tokio::test]
async fn catalog_prerequisites_parent_unlock_intro_seen_and_v1_snapshot_compat() {
    let guard = TempDirGuard::new("catalog");
    let (services, pool, db_path) = setup_services_in_dir(guard.path()).await;

    // 1. Catálogo unificado na ordem canônica
    let catalog = services.list_track_catalog();
    assert_eq!(catalog, track_catalog());
    assert_eq!(catalog.len(), 9);
    assert_eq!(
        catalog.iter().map(|c| c.track).collect::<Vec<_>>(),
        vec![
            Track::Addition,
            Track::Subtraction,
            Track::Multiplication,
            Track::Division,
            Track::Factors,
            Track::Fractions,
            Track::Decimals,
            Track::Percent,
            Track::Powers,
        ]
    );
    assert_eq!(
        catalog[4].prerequisites,
        vec![
            Prerequisite {
                track: Track::Multiplication,
                min_stage_index: 5
            },
            Prerequisite {
                track: Track::Division,
                min_stage_index: 2
            },
        ]
    );

    let student = services
        .create_student(&CreateStudentInput {
            name: "Lucas".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("create student");

    // 2. Estado inicial: factors bloqueada com ambos os pré-requisitos faltando
    let statuses = services
        .get_track_status(&student.id)
        .await
        .expect("track status");
    let factors_status = statuses
        .iter()
        .find(|s| s.track == Track::Factors)
        .expect("factors status");
    assert!(!factors_status.unlocked);
    assert_eq!(factors_status.reason, TrackUnlockReason::Locked);
    assert_eq!(factors_status.missing.len(), 2);

    // 3. Bloqueio tipado (track_locked) em TODOS os 4 pontos de entrada
    let err_block = services
        .start_block(&student.id, Track::Factors, TZ_SP)
        .await
        .unwrap_err();
    assert!(err_block.is_track_locked());
    assert_eq!(err_block.track_locked_id(), Some(Track::Factors));

    let err_place = services
        .start_placement(&student.id, Track::Factors)
        .await
        .unwrap_err();
    assert!(err_place.is_track_locked());

    let err_ws = services
        .create_worksheets(&student.id, Track::Factors, None, 1)
        .await
        .unwrap_err();
    assert!(err_ws.is_track_locked());

    let err_pws = services
        .create_placement_worksheet(&student.id, Track::Factors)
        .await
        .unwrap_err();
    assert!(err_pws.is_track_locked());

    // 4. Plano diário inclui factors com unlocked=false e nunca a escolhe como next_track
    let plan = services
        .get_daily_plan(&student.id, TZ_SP)
        .await
        .expect("daily plan");
    assert_eq!(plan.tracks.len(), 9);
    let plan_factors = plan
        .tracks
        .iter()
        .find(|t| t.track == Track::Factors)
        .expect("plan factors");
    assert!(!plan_factors.unlocked);
    assert_ne!(plan.next_track, Some(Track::Factors));

    // 5. Liberação manual exige token válido do Painel dos Pais
    services
        .setup_parent_pin("1234", "1234")
        .await
        .expect("setup pin");
    assert!(services
        .set_track_unlocked("invalid-token", &student.id, Track::Factors, true)
        .await
        .is_err());

    let unlock_res = services
        .unlock_parent_panel("1234")
        .await
        .expect("unlock panel");
    let unlocked_item = services
        .set_track_unlocked(&unlock_res.token, &student.id, Track::Factors, true)
        .await
        .expect("set_track_unlocked true");
    assert!(unlocked_item.unlocked);
    assert_eq!(unlocked_item.reason, TrackUnlockReason::ParentUnlocked);
    assert!(unlocked_item.missing.is_empty());

    // 6. Agora factors.01 pode iniciar bloco, expõe layout=blank e stage_intro_seen=false
    let started = services
        .start_block(&student.id, Track::Factors, TZ_SP)
        .await
        .expect("start factors block");
    assert_eq!(
        started.stage_id,
        StageId::new(Track::Factors, 1).expect("f1")
    );
    assert!(!started.stage_intro_seen);
    assert!(started
        .questions
        .iter()
        .all(|q| q.layout == QuestionLayout::Blank));

    // 7. mark_stage_intro_seen é idempotente e persiste em setting
    let f1 = StageId::new(Track::Factors, 1).expect("f1");
    services
        .mark_stage_intro_seen(&student.id, &f1)
        .await
        .expect("mark intro seen 1");
    services
        .mark_stage_intro_seen(&student.id, &f1)
        .await
        .expect("mark intro seen 2 (idempotent)");

    let started2 = services
        .start_block(&student.id, Track::Factors, TZ_SP)
        .await
        .expect("start factors block 2");
    assert!(started2.stage_intro_seen);

    // 8. Bloquear novamente pelo painel quando ainda sem progresso volta para Locked
    let relocked = services
        .set_track_unlocked(&unlock_res.token, &student.id, Track::Factors, false)
        .await
        .expect("relock factors");
    assert!(!relocked.unlocked);
    assert_eq!(relocked.reason, TrackUnlockReason::Locked);

    // 9. Progresso parcial (mul.05 sem div.02) continua bloqueado mostrando apenas div.02 faltando
    let ts = "2026-12-05T12:00:00Z";
    services
        .stores
        .progress
        .upsert(&StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student.id.clone(),
            track: Track::Multiplication,
            current_stage_id: StageId::new(Track::Multiplication, 5).expect("m5"),
            consecutive_approvals: 0,
            time_goal_tightened: false,
            placed_by_placement: false,
            created_at: ts.to_string(),
            updated_at: ts.to_string(),
            deleted_at: None,
        })
        .await
        .expect("upsert mul.05");

    let partial_status = services
        .get_track_status(&student.id)
        .await
        .expect("partial status")
        .into_iter()
        .find(|s| s.track == Track::Factors)
        .expect("factors");
    assert!(!partial_status.unlocked);
    assert_eq!(
        partial_status.missing,
        vec![Prerequisite {
            track: Track::Division,
            min_stage_index: 2
        }]
    );

    // 10. Completando div.02, factors libera automaticamente via PrerequisiteMet
    services
        .stores
        .progress
        .upsert(&StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student.id.clone(),
            track: Track::Division,
            current_stage_id: StageId::new(Track::Division, 2).expect("d2"),
            consecutive_approvals: 0,
            time_goal_tightened: false,
            placed_by_placement: false,
            created_at: ts.to_string(),
            updated_at: ts.to_string(),
            deleted_at: None,
        })
        .await
        .expect("upsert div.02");

    let met_status = services
        .get_track_status(&student.id)
        .await
        .expect("met status")
        .into_iter()
        .find(|s| s.track == Track::Factors)
        .expect("factors");
    assert!(met_status.unlocked);
    assert_eq!(met_status.reason, TrackUnlockReason::PrerequisiteMet);

    // 11. Folha v1 antiga (snapshot sem campo "layout") reimprime e corrige identicamente
    let legacy_items: Vec<serde_json::Value> = (1..=20_u32)
        .map(|pos| {
            serde_json::json!({
                "position": pos,
                "stage_id": "addition.01",
                "prompt": "2 + 1",
                "answer": { "kind": "integer", "value": 3 },
                "error_tags": []
            })
        })
        .collect();
    let legacy_json = serde_json::json!({
        "engine_version": 1,
        "stage_id": "addition.01",
        "items": legacy_items
    })
    .to_string();

    sqlx::query(
        "INSERT INTO worksheet (id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at)
         VALUES ('ws-legacy-v1', 'F-0500', ?, 'addition', 'addition.01', 'practice', 20, '7', 1, ?, 'pending', 0, NULL, NULL, ?, ?, NULL)",
    )
    .bind(&student.id)
    .bind(&legacy_json)
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("insert v1 worksheet");

    let printable = services
        .get_worksheet_for_print("ws-legacy-v1")
        .await
        .expect("reprint legacy v1 worksheet");
    assert_eq!(printable.questions.len(), 20);
    assert!(printable
        .questions
        .iter()
        .all(|q| q.layout == QuestionLayout::Equation));

    let answers: Vec<degrau_core::GradeAnswerItem> = (1..=20_u32)
        .map(|pos| degrau_core::GradeAnswerItem {
            position: pos,
            given_answer: "3".to_string(),
        })
        .collect();
    let graded = services
        .grade_worksheet(
            &student.id,
            "ws-legacy-v1",
            &GradeSubmission::Answers { answers },
            80,
            TZ_SP,
        )
        .await
        .expect("grade legacy v1 worksheet");
    assert_eq!(graded.evaluation.accuracy_percent, 100);
    assert_eq!(graded.evaluation.outcome, Outcome::Advance);

    // 12. Verificar que track_unlock e intro_seen sobrevivem a backup/restore
    services
        .set_track_unlocked(&unlock_res.token, &student.id, Track::Factors, true)
        .await
        .expect("re-set manual unlock");
    let backup_path = guard.path().join("roundtrip-v4.db");
    degrau_store_sqlite::export_sqlite_backup(&pool, &backup_path)
        .await
        .expect("export roundtrip");
    pool.close().await;

    let restored_dir = TempDirGuard::new("roundtrip_restore");
    let restored_db = restored_dir.path().join("degrau.db");
    let p_init = init_db(&restored_db).await.expect("init restored");
    p_init.close().await;
    stage_pending_restore(&backup_path, &restored_db)
        .await
        .expect("stage roundtrip");
    apply_pending_restore(&restored_db)
        .await
        .expect("apply roundtrip");
    let (restored_services, restored_pool, _) = setup_services_in_dir(restored_dir.path()).await;
    let restored_prog = restored_services
        .get_progress(&student.id)
        .await
        .expect("restored progress");
    let f_prog = restored_prog
        .tracks
        .iter()
        .find(|t| t.track == Track::Factors)
        .expect("restored factors");
    assert!(
        f_prog.stage_intro_seen,
        "intro_seen deve sobreviver ao backup/restore"
    );
    assert!(f_prog.unlocked);
    let _ = (
        db_path,
        BlockOrigin::Screen,
        ProgressState::initial(Track::Factors),
        SubmittedAnswerInput {
            position: 1,
            given_answer: "24".to_string(),
            elapsed_ms: 1000,
        },
        WorksheetKind::Practice,
        WorksheetStatus::Pending,
    );
    restored_pool.close().await;
}
