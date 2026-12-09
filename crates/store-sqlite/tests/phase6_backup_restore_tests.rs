use degrau_core::{
    BackupValidationReason, CoreError, CoreServices, CreateStudentInput, FixedClock,
    FixedSeedSource, GradeAnswerItem, GradeSubmission, RestoreNotice, RestoreOutcome, StageId,
    SubmittedAnswerInput, Track, SETTING_CURRENT_STUDENT_ID, SETTING_LAST_BACKUP_AT,
    SETTING_LAST_RESTORE_AT,
};
use degrau_store_sqlite::sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use degrau_store_sqlite::{
    apply_pending_restore, backup_temp_path, close_db_pool, init_db, inspect_sqlite_backup,
    pre_restore_path, restore_pending_path, shm_path, wal_path, SqliteStore, CURRENT_MAX_MIGRATION,
    EMBEDDED_MIGRATOR,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

// 2026-12-01T15:00:00Z (12:00 local em UTC-3)
const BASE_UNIX: i64 = 1_796_137_200;
const DAY_SECONDS: i64 = 86_400;
const TZ_SP: i32 = -180;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("degrau_{prefix}_{}", Uuid::now_v7()));
        std::fs::create_dir_all(&path).expect("criar temp_dir");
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

fn solve_prompt(prompt: &str) -> String {
    let parts: Vec<&str> = prompt.split_whitespace().collect();
    let a: i64 = parts[0].parse().expect("operando a");
    let b: i64 = parts[2].parse().expect("operando b");
    match parts[1] {
        "+" => (a + b).to_string(),
        "−" | "-" => (a - b).to_string(),
        "×" | "*" => (a * b).to_string(),
        "÷" | "/" => {
            let q = a / b;
            let r = a % b;
            if r == 0 {
                q.to_string()
            } else {
                format!("{q} r {r}")
            }
        }
        other => panic!("Operador inesperado: {other}"),
    }
}

async fn complete_one_screen_block(services: &CoreServices, student_id: &str, track: Track) {
    let started = services
        .start_block(student_id, track, TZ_SP)
        .await
        .expect("start_block");
    let answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 2_500,
        })
        .collect();
    services
        .submit_block(&started.block_id, &answers)
        .await
        .expect("submit_block");
}

async fn populate_rich_dataset(services: &CoreServices) -> String {
    let alice = services
        .create_student(&CreateStudentInput {
            name: "Alice".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("criar Alice");
    let bruno = services
        .create_student(&CreateStudentInput {
            name: "Bruno".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("criar Bruno");
    services
        .set_current_student(&alice.id)
        .await
        .expect("selecionar Alice");

    complete_one_screen_block(services, &alice.id, Track::Addition).await;
    complete_one_screen_block(services, &bruno.id, Track::Subtraction).await;

    let sheets = services
        .create_worksheets(&alice.id, Track::Addition, None, 2)
        .await
        .expect("gerar folhas");
    services
        .mark_worksheet_printed(&sheets[0].worksheet_id)
        .await
        .expect("marcar impressa");
    let key = services
        .get_answer_key(&sheets[0].worksheet_id)
        .await
        .expect("obter gabarito");
    let answers: Vec<GradeAnswerItem> = key
        .items
        .iter()
        .map(|item| GradeAnswerItem {
            position: item.position,
            given_answer: item.expected_display.clone(),
        })
        .collect();
    services
        .grade_worksheet(
            &alice.id,
            &sheets[0].worksheet_id,
            &GradeSubmission::Answers { answers },
            90,
            TZ_SP,
        )
        .await
        .expect("corrigir folha");

    alice.id
}

async fn snapshot_table_rows(
    pool: &degrau_store_sqlite::DbPool,
    table: &str,
    columns: &str,
) -> Vec<String> {
    let query = format!("SELECT {columns} FROM {table} ORDER BY id ASC");
    let rows = degrau_store_sqlite::sqlx::query(&query)
        .fetch_all(pool)
        .await
        .unwrap_or_else(|e| panic!("falha ao consultar {table}: {e}"));
    let col_count = columns.split(',').count();
    rows.into_iter()
        .map(|row| {
            let mut vals = Vec::with_capacity(col_count);
            for i in 0..col_count {
                use degrau_store_sqlite::sqlx::Row;
                let v: Option<String> = row
                    .try_get::<Option<String>, _>(i)
                    .or_else(|_| {
                        row.try_get::<Option<i64>, _>(i)
                            .map(|opt| opt.map(|n| n.to_string()))
                    })
                    .expect("ler coluna");
                vals.push(v.unwrap_or_else(|| "<NULL>".to_string()));
            }
            vals.join("|")
        })
        .collect()
}

#[tokio::test]
async fn backup_export_valid_and_restore_matches_all_six_tables_row_by_row() {
    let dir = TempDirGuard::new("backup_row_eq");
    let db_path = dir.path().join("degrau.db");
    let backup_path = dir.path().join("degrau-backup-20261201-120000.db");

    let clock = Arc::new(FixedClock::new(BASE_UNIX));
    let pool = init_db(&db_path).await.expect("init_db");
    let services = CoreServices::with_seed_and_clock(
        SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle(),
        Arc::new(FixedSeedSource::stepping(100)),
        clock.clone(),
    );

    populate_rich_dataset(&services).await;

    // Captura linha a linha todas as 6 tabelas ANTES do backup
    let orig_students = snapshot_table_rows(
        &pool,
        "student",
        "id, name, birth_year, active, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_progress = snapshot_table_rows(
        &pool,
        "student_progress",
        "id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_sessions = snapshot_table_rows(
        &pool,
        "session",
        "id, student_id, started_at, ended_at, origin, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_blocks = snapshot_table_rows(
        &pool,
        "block_result",
        "id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_attempts = snapshot_table_rows(
        &pool,
        "attempt",
        "id, block_result_id, student_id, stage_id, origin, position, prompt, expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_worksheets = snapshot_table_rows(
        &pool,
        "worksheet",
        "id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at",
    )
    .await;

    assert_eq!(orig_students.len(), 2);
    assert!(!orig_progress.is_empty());
    assert!(!orig_sessions.is_empty());
    assert_eq!(orig_blocks.len(), 3);
    assert_eq!(orig_attempts.len(), 60);
    assert_eq!(orig_worksheets.len(), 2);

    // Exporta backup e verifica resultado + inspeção
    let exported = services
        .export_backup_to(&backup_path)
        .await
        .expect("export_backup_to");
    assert_eq!(exported.file_name, "degrau-backup-20261201-120000.db");
    assert!(exported.size_bytes > 0);
    assert!(!backup_temp_path(&backup_path).exists());

    let info = inspect_sqlite_backup(&backup_path)
        .await
        .expect("backup gerado deve ser válido");
    assert_eq!(info.schema_version, CURRENT_MAX_MIGRATION);
    assert_eq!(info.students_count, 2);
    assert_eq!(info.blocks_count, 3);
    assert_eq!(info.worksheets_count, 2);
    assert!(info.last_activity_at.is_some());
    assert_eq!(info.file_size_bytes, exported.size_bytes);

    close_db_pool(&pool).await;

    // Restaura num banco totalmente novo e compara linha a linha as 6 tabelas
    let restored_dir = TempDirGuard::new("backup_restored_new");
    let restored_db = restored_dir.path().join("degrau.db");
    std::fs::copy(&backup_path, restore_pending_path(&restored_db)).expect("copiar pending");

    let outcome = apply_pending_restore(&restored_db)
        .await
        .expect("apply_pending_restore");
    assert_eq!(outcome, RestoreOutcome::Applied);

    let restored_pool = init_db(&restored_db).await.expect("init restored db");
    assert_eq!(
        snapshot_table_rows(
            &restored_pool,
            "student",
            "id, name, birth_year, active, created_at, updated_at, deleted_at",
        )
        .await,
        orig_students
    );
    assert_eq!(
        snapshot_table_rows(
            &restored_pool,
            "student_progress",
            "id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at",
        )
        .await,
        orig_progress
    );
    assert_eq!(
        snapshot_table_rows(
            &restored_pool,
            "session",
            "id, student_id, started_at, ended_at, origin, created_at, updated_at, deleted_at",
        )
        .await,
        orig_sessions
    );
    assert_eq!(
        snapshot_table_rows(
            &restored_pool,
            "block_result",
            "id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at",
        )
        .await,
        orig_blocks
    );
    assert_eq!(
        snapshot_table_rows(
            &restored_pool,
            "attempt",
            "id, block_result_id, student_id, stage_id, origin, position, prompt, expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at, deleted_at",
        )
        .await,
        orig_attempts
    );
    assert_eq!(
        snapshot_table_rows(
            &restored_pool,
            "worksheet",
            "id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at",
        )
        .await,
        orig_worksheets
    );

    close_db_pool(&restored_pool).await;
}

#[tokio::test]
async fn backup_with_pending_wal_and_active_db_plus_residual_tmp_and_failure_cleanup() {
    let dir = TempDirGuard::new("backup_wal_tmp");
    let db_path = dir.path().join("degrau.db");

    let clock = Arc::new(FixedClock::new(BASE_UNIX));
    let pool = init_db(&db_path).await.expect("init_db");
    let services = CoreServices::with_seed_and_clock(
        SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle(),
        Arc::new(FixedSeedSource::stepping(200)),
        clock.clone(),
    );

    // 1. Falha no meio (diretório de destino inexistente) não grava last_backup_at nem deixa arquivo parcial
    let missing_dir_dest = dir.path().join("nao-existe").join("backup.db");
    let fail_res = services.export_backup_to(&missing_dir_dest).await;
    assert!(fail_res.is_err());
    assert!(!missing_dir_dest.exists());
    assert!(!backup_temp_path(&missing_dir_dest).exists());
    assert!(services
        .get_setting(SETTING_LAST_BACKUP_AT)
        .await
        .expect("get setting")
        .is_none());

    // Destino que aponta para um diretório existente também falha no rename sem corromper nem gravar last_backup_at
    let dir_as_dest = dir.path().join("pasta-destino");
    std::fs::create_dir_all(&dir_as_dest).expect("mkdir");
    let fail_dir_res = services.export_backup_to(&dir_as_dest).await;
    assert!(fail_dir_res.is_err());
    assert!(!backup_temp_path(&dir_as_dest).exists());
    assert!(services
        .get_setting(SETTING_LAST_BACKUP_AT)
        .await
        .expect("get setting")
        .is_none());

    // 2. Escrita em WAL pendente (sem checkpoint) com leitor concorrente mantendo o banco em uso
    let student = services
        .create_student(&CreateStudentInput {
            name: "WalAluno".to_string(),
            birth_year: Some(2017),
        })
        .await
        .expect("criar aluno");
    complete_one_screen_block(&services, &student.id, Track::Addition).await;

    // Abre transação de leitura em paralelo para manter o WAL ativo e o banco em uso
    let mut reader_tx = pool.begin().await.expect("begin reader tx");
    let count_in_tx: i64 = degrau_store_sqlite::sqlx::query_scalar("SELECT COUNT(*) FROM student")
        .fetch_one(&mut *reader_tx)
        .await
        .expect("count in tx");
    assert_eq!(count_in_tx, 1);

    // Cria um .tmp residual ao lado do destino
    let dest = dir.path().join("backup-wal.db");
    let residual_tmp = backup_temp_path(&dest);
    std::fs::write(&residual_tmp, b"lixo residual de tentativa anterior")
        .expect("criar tmp residual");
    assert!(residual_tmp.exists());

    // Exporta enquanto a transação de leitura mantém o banco em uso e o WAL pendente
    let exported = services
        .export_backup_to(&dest)
        .await
        .expect("backup com WAL pendente e .tmp residual deve funcionar");
    assert!(dest.exists());
    assert!(
        !residual_tmp.exists(),
        ".tmp residual deve ter sido removido"
    );
    assert!(exported.size_bytes > 0);

    reader_tx.rollback().await.expect("end reader tx");

    // Verifica que os dados recém-gravados no WAL estão no arquivo de backup
    let info = inspect_sqlite_backup(&dest)
        .await
        .expect("inspecionar backup");
    assert_eq!(info.students_count, 1);
    assert_eq!(info.blocks_count, 1);

    // last_backup_at gravado SOMENTE após sucesso, com timestamp exato do FixedClock
    let last_backup = services
        .get_setting(SETTING_LAST_BACKUP_AT)
        .await
        .expect("get last_backup_at")
        .expect("last_backup_at deve existir após sucesso");
    assert_eq!(last_backup.setting_value, exported.created_at);

    close_db_pool(&pool).await;
}

#[tokio::test]
async fn inspect_backup_rejects_all_invalid_cases_with_typed_reasons_and_accepts_older_schema() {
    let dir = TempDirGuard::new("backup_inspect");

    // 1. Arquivo vazio -> NotSqlite
    let empty_file = dir.path().join("empty.db");
    std::fs::write(&empty_file, b"").expect("write empty");
    let err = inspect_sqlite_backup(&empty_file).await.unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)));
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::NotSqlite)
    );

    // 2. Texto qualquer -> NotSqlite
    let text_file = dir.path().join("notes.db");
    std::fs::write(&text_file, "isto não é um arquivo SQLite").expect("write text");
    let err = inspect_sqlite_backup(&text_file).await.unwrap_err();
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::NotSqlite)
    );

    // 3. SQLite de outro app (sem _sqlx_migrations) -> ForeignSchema
    let other_app_db = dir.path().join("other-app.db");
    {
        let opts = SqliteConnectOptions::new()
            .filename(&other_app_db)
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .expect("open other app db");
        degrau_store_sqlite::sqlx::query("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT)")
            .execute(&pool)
            .await
            .expect("create other table");
        close_db_pool(&pool).await;
    }
    let err = inspect_sqlite_backup(&other_app_db).await.unwrap_err();
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::ForeignSchema)
    );

    // Base válida v3 para derivar cenários de corrupção, versão futura, checksum e tabela ausente
    let base_db = dir.path().join("base-v3.db");
    let valid_backup = dir.path().join("valid-v3.db");
    {
        let pool = init_db(&base_db).await.expect("init base v3");
        let services = CoreServices::with_seed_and_clock(
            SqliteStore::with_db_path(pool.clone(), base_db.clone()).into_bundle(),
            Arc::new(FixedSeedSource::stepping(300)),
            Arc::new(FixedClock::new(BASE_UNIX)),
        );
        services
            .create_student(&CreateStudentInput {
                name: "Clara".to_string(),
                birth_year: Some(2016),
            })
            .await
            .expect("criar Clara");
        services
            .export_backup_to(&valid_backup)
            .await
            .expect("export base v3");
        close_db_pool(&pool).await;
    }

    // 4a. Arquivo truncado com cabeçalho SQLite -> Corrupt
    let truncated_db = dir.path().join("truncated.db");
    let full_bytes = std::fs::read(&valid_backup).expect("read valid backup");
    std::fs::write(&truncated_db, &full_bytes[..64]).expect("write truncated");
    let err = inspect_sqlite_backup(&truncated_db).await.unwrap_err();
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::Corrupt)
    );

    // 4b. Arquivo SQLite com bytes corrompidos no cabeçalho B-tree da página 1 -> Corrupt
    let corrupted_db = dir.path().join("corrupted.db");
    let mut bad_bytes = full_bytes.clone();
    for b in &mut bad_bytes[100..256] {
        *b ^= 0xFF;
    }
    std::fs::write(&corrupted_db, &bad_bytes).expect("write corrupted");
    let err = inspect_sqlite_backup(&corrupted_db).await.unwrap_err();
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::Corrupt)
    );

    // 4c. Arquivo SQLite truncado pela metade -> Corrupt
    let half_truncated_db = dir.path().join("half-truncated.db");
    std::fs::write(&half_truncated_db, &full_bytes[..full_bytes.len() / 2])
        .expect("write half truncated");
    let err = inspect_sqlite_backup(&half_truncated_db).await.unwrap_err();
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::Corrupt)
    );

    // 5. Schema mais novo que o app (versão 999 em _sqlx_migrations) -> NewerThanApp
    let newer_db = dir.path().join("newer-999.db");
    std::fs::copy(&valid_backup, &newer_db).expect("copy newer");
    {
        let opts = SqliteConnectOptions::new().filename(&newer_db);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .expect("open newer");
        degrau_store_sqlite::sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, installed_on, success, checksum, execution_time) VALUES (999, 'future', CURRENT_TIMESTAMP, 1, X'010203', 1)",
        )
        .execute(&pool)
        .await
        .expect("insert 999");
        close_db_pool(&pool).await;
    }
    let err = inspect_sqlite_backup(&newer_db).await.unwrap_err();
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::NewerThanApp)
    );

    // 6. Checksum divergente -> ForeignSchema
    let bad_checksum_db = dir.path().join("bad-checksum.db");
    std::fs::copy(&valid_backup, &bad_checksum_db).expect("copy checksum");
    {
        let opts = SqliteConnectOptions::new().filename(&bad_checksum_db);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .expect("open checksum");
        degrau_store_sqlite::sqlx::query(
            "UPDATE _sqlx_migrations SET checksum = X'DEADBEEF' WHERE version = 1",
        )
        .execute(&pool)
        .await
        .expect("corrupt checksum");
        close_db_pool(&pool).await;
    }
    let err = inspect_sqlite_backup(&bad_checksum_db).await.unwrap_err();
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::ForeignSchema)
    );

    // 7. Tabela obrigatória ausente (DROP TABLE worksheet em v3) -> MissingTables
    let missing_table_db = dir.path().join("missing-table.db");
    std::fs::copy(&valid_backup, &missing_table_db).expect("copy missing table");
    {
        let opts = SqliteConnectOptions::new().filename(&missing_table_db);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .expect("open missing table");
        degrau_store_sqlite::sqlx::query("DROP TABLE worksheet")
            .execute(&pool)
            .await
            .expect("drop worksheet");
        close_db_pool(&pool).await;
    }
    let err = inspect_sqlite_backup(&missing_table_db).await.unwrap_err();
    assert_eq!(
        err.backup_validation_reason(),
        Some(BackupValidationReason::MissingTables)
    );

    // 8. Backup mais antigo (somente 0001 + 0002, sem worksheet): aceito pela inspeção e migrado para 0003 no boot!
    let older_v2_backup = dir.path().join("older-v2.db");
    {
        let opts = SqliteConnectOptions::new()
            .filename(&older_v2_backup)
            .create_if_missing(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .expect("create v2 backup");

        // Cria _sqlx_migrations no mesmo formato do sqlx e aplica somente 0001 e 0002 com checksums oficiais
        degrau_store_sqlite::sqlx::query(
            r#"
            CREATE TABLE _sqlx_migrations (
                version BIGINT PRIMARY KEY,
                description TEXT NOT NULL,
                installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
                success BOOLEAN NOT NULL,
                checksum BLOB NOT NULL,
                execution_time BIGINT NOT NULL
            )
            "#,
        )
        .execute(&pool)
        .await
        .expect("create _sqlx_migrations");

        for mig in EMBEDDED_MIGRATOR.iter().filter(|m| m.version <= 2) {
            degrau_store_sqlite::sqlx::raw_sql(&mig.sql)
                .execute(&pool)
                .await
                .expect("apply migration <= 2");
            degrau_store_sqlite::sqlx::query(
                "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (?, ?, 1, ?, 1)",
            )
            .bind(mig.version)
            .bind(mig.description.as_ref())
            .bind(mig.checksum.as_ref())
            .execute(&pool)
            .await
            .expect("record migration");
        }

        // Insere 1 aluno no backup v2
        degrau_store_sqlite::sqlx::query(
            "INSERT INTO student (id, name, birth_year, active, created_at, updated_at, deleted_at) VALUES (?, 'Antigo', 2014, 1, '2026-11-01T12:00:00Z', '2026-11-01T12:00:00Z', NULL)",
        )
        .bind(Uuid::now_v7().to_string())
        .execute(&pool)
        .await
        .expect("insert v2 student");

        close_db_pool(&pool).await;
    }

    let older_info = inspect_sqlite_backup(&older_v2_backup)
        .await
        .expect("backup v2 (0001+0002) deve ser aceito");
    assert_eq!(older_info.schema_version, 2);
    assert_eq!(older_info.students_count, 1);
    assert_eq!(older_info.worksheets_count, 0);

    // Simula boot com o backup v2 pendente -> aplica e migra para 0003!
    let target_db = dir.path().join("boot-from-v2.db");
    std::fs::copy(&older_v2_backup, restore_pending_path(&target_db)).expect("stage v2");
    let outcome = apply_pending_restore(&target_db)
        .await
        .expect("apply v2 restore");
    assert_eq!(outcome, RestoreOutcome::Applied);

    let migrated_pool = init_db(&target_db)
        .await
        .expect("init_db deve migrar v2 -> v3");
    let migrated_store = SqliteStore::with_db_path(migrated_pool.clone(), target_db.clone());
    let migrated_services = CoreServices::new(migrated_store.into_bundle());
    let storage = migrated_services
        .get_storage_info(&target_db, dir.path(), "0.7.0")
        .await
        .expect("storage info");
    assert_eq!(storage.schema_version, CURRENT_MAX_MIGRATION);
    let students = migrated_services.list_students().await.expect("list");
    assert_eq!(students.len(), 1);
    assert_eq!(students[0].name, "Antigo");
    // Confirma que a tabela worksheet (0003) agora existe e aceita criação
    let ws = migrated_services
        .create_worksheets(&students[0].id, Track::Addition, None, 1)
        .await
        .expect("criar folha após migração 0003");
    assert_eq!(ws.len(), 1);

    close_db_pool(&migrated_pool).await;
}

#[tokio::test]
async fn restore_lifecycle_pending_pre_restore_overwrite_invalid_noop_tokens_and_orphan_current_student(
) {
    let dir = TempDirGuard::new("restore_lifecycle");
    let db_path = dir.path().join("degrau.db");
    let backup_a_path = dir.path().join("backup-a.db");
    let backup_b_path = dir.path().join("backup-b.db");

    // 1. Nada pendente -> NothingPending (idempotente)
    assert_eq!(
        apply_pending_restore(&db_path).await.expect("noop 1"),
        RestoreOutcome::NothingPending
    );

    // Cria banco A com aluno "Davi" e exporta backup A
    let clock = Arc::new(FixedClock::new(BASE_UNIX));
    {
        let pool = init_db(&db_path).await.expect("init A");
        let services = CoreServices::with_seed_and_clock(
            SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle(),
            Arc::new(FixedSeedSource::stepping(400)),
            clock.clone(),
        );
        let davi = services
            .create_student(&CreateStudentInput {
                name: "Davi".to_string(),
                birth_year: Some(2016),
            })
            .await
            .expect("criar Davi");
        services
            .set_current_student(&davi.id)
            .await
            .expect("selecionar Davi");
        services
            .export_backup_to(&backup_a_path)
            .await
            .expect("export A");

        // Modifica banco atual adicionando "Elena" e exporta backup B (com current_student_id apontando para aluno que NÃO existe em B)
        let elena = services
            .create_student(&CreateStudentInput {
                name: "Elena".to_string(),
                birth_year: Some(2015),
            })
            .await
            .expect("criar Elena");
        services
            .set_current_student(&elena.id)
            .await
            .expect("selecionar Elena");
        services
            .export_backup_to(&backup_b_path)
            .await
            .expect("export B");

        // Simula também um backup A onde current_student_id aponta para UUID inexistente
        // (já vamos testar isso com o banco atual após restaurar!)

        // Testa tokens: desconhecido, expirado e uso duplo
        assert!(matches!(
            services.stage_restore_from_token("token-inexistente").await,
            Err(CoreError::Validation(_))
        ));

        let candidate_exp = services
            .register_restore_candidate(backup_a_path.clone())
            .await
            .expect("registrar candidato para expirar");
        services
            .clear_pending_restore_tokens()
            .expect("simular reinício expirando tokens");
        assert!(matches!(
            services
                .stage_restore_from_token(&candidate_exp.token)
                .await,
            Err(CoreError::Validation(_))
        ));

        let candidate = services
            .register_restore_candidate(backup_a_path.clone())
            .await
            .expect("registrar candidato A");
        let staged = services
            .stage_restore_from_token(&candidate.token)
            .await
            .expect("stage restore A");
        assert!(staged.staged && staged.requires_reopen);
        assert!(restore_pending_path(&db_path).exists());

        // Uso duplo do mesmo token deve falhar
        assert!(matches!(
            services.stage_restore_from_token(&candidate.token).await,
            Err(CoreError::Validation(_))
        ));

        close_db_pool(&pool).await;
    }

    // Garante existência de -wal e -shm artificiais antes do boot para comprovar limpeza.
    // Com `close_db_pool`, todas as conexões e mapeamentos `-shm` já foram encerrados deterministicamente.
    for (p, data) in [
        (wal_path(&db_path), b"wal-antigo".as_slice()),
        (shm_path(&db_path), b"shm-antigo".as_slice()),
    ] {
        std::fs::write(&p, data)
            .unwrap_or_else(|e| panic!("falha ao criar arquivo sintético {}: {e}", p.display()));
    }

    // 2. Boot com pending válido: troca banco, cria .pre-restore, remove -wal/-shm, grava last_restore_at e aviso
    let outcome = apply_pending_restore(&db_path)
        .await
        .expect("apply restore A");
    assert_eq!(outcome, RestoreOutcome::Applied);
    assert!(!restore_pending_path(&db_path).exists());
    assert!(pre_restore_path(&db_path).exists());
    assert!(!wal_path(&db_path).exists());
    assert!(!shm_path(&db_path).exists());

    // Confirma que .pre-restore guarda o banco anterior (que tinha 2 alunos: Davi + Elena)
    let pre_info = inspect_sqlite_backup(&pre_restore_path(&db_path))
        .await
        .expect(".pre-restore deve ser válido");
    assert_eq!(pre_info.students_count, 2);

    {
        let pool = init_db(&db_path).await.expect("reopen after restore A");
        let services = CoreServices::with_seed_and_clock(
            SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle(),
            Arc::new(FixedSeedSource::stepping(401)),
            Arc::new(FixedClock::new(BASE_UNIX + DAY_SECONDS)),
        );
        services
            .record_boot_restore_outcome(&outcome)
            .await
            .expect("record boot outcome");

        let students = services.list_students().await.expect("list restored");
        assert_eq!(students.len(), 1);
        assert_eq!(students[0].name, "Davi");

        let last_restore = services
            .get_setting(SETTING_LAST_RESTORE_AT)
            .await
            .expect("get last_restore_at");
        assert!(last_restore.is_some());

        let status = services
            .get_backup_status(TZ_SP)
            .await
            .expect("backup status");
        assert_eq!(
            status.restore_outcome_pending_notice,
            Some(RestoreNotice::Applied)
        );
        services.ack_restore_notice().await.expect("ack notice");
        let status_after_ack = services
            .get_backup_status(TZ_SP)
            .await
            .expect("backup status after ack");
        assert_eq!(status_after_ack.restore_outcome_pending_notice, None);

        // Testa current_student_id órfão (apontando para aluno inexistente) -> get_current_student limpa e retorna None
        services
            .set_setting(SETTING_CURRENT_STUDENT_ID, &Uuid::now_v7().to_string())
            .await
            .expect("set orphan current_student_id");
        let current = services
            .get_current_student()
            .await
            .expect("get_current_student");
        assert!(current.is_none());
        assert!(services
            .get_setting(SETTING_CURRENT_STUDENT_ID)
            .await
            .expect("check cleaned setting")
            .is_none());

        close_db_pool(&pool).await;
    }

    // 3. Pending inválido -> descartado, banco atual intacto, Discarded com motivo
    std::fs::write(
        restore_pending_path(&db_path),
        b"arquivo corrompido qualquer",
    )
    .expect("escrever pending invalido");
    let invalid_outcome = apply_pending_restore(&db_path)
        .await
        .expect("apply invalid pending");
    assert_eq!(
        invalid_outcome,
        RestoreOutcome::Discarded {
            reason: BackupValidationReason::NotSqlite
        }
    );
    assert!(!restore_pending_path(&db_path).exists());
    // Banco atual continua intacto com "Davi"
    let info_intact = inspect_sqlite_backup(&db_path)
        .await
        .expect("banco atual intacto");
    assert_eq!(info_intact.students_count, 1);

    // 4. Segunda restauração substitui .pre-restore anterior (antes tinha 2 alunos; agora deve passar a ter 1 aluno: Davi)
    std::fs::copy(&backup_b_path, restore_pending_path(&db_path)).expect("stage B");
    let second_outcome = apply_pending_restore(&db_path)
        .await
        .expect("apply restore B");
    assert_eq!(second_outcome, RestoreOutcome::Applied);

    let pre_info_replaced = inspect_sqlite_backup(&pre_restore_path(&db_path))
        .await
        .expect(".pre-restore substituído");
    assert_eq!(pre_info_replaced.students_count, 1);

    let current_info_b = inspect_sqlite_backup(&db_path)
        .await
        .expect("banco atual agora é B");
    assert_eq!(current_info_b.students_count, 2);

    // 5. Idempotência após restauração concluída (nada pendente)
    assert_eq!(
        apply_pending_restore(&db_path).await.expect("noop final"),
        RestoreOutcome::NothingPending
    );
}

#[tokio::test]
async fn backup_reminder_rules_with_fixed_clock_timezone_and_storage_info() {
    let dir = TempDirGuard::new("backup_reminder");
    let db_path = dir.path().join("degrau.db");
    let log_dir = dir.path().join("logs");
    std::fs::create_dir_all(&log_dir).expect("mkdir logs");
    let backup_path = dir.path().join("snapshot.db");

    let clock = Arc::new(FixedClock::new(BASE_UNIX));
    let pool = init_db(&db_path).await.expect("init_db");
    let services = CoreServices::with_seed_and_clock(
        SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle(),
        Arc::new(FixedSeedSource::stepping(500)),
        clock.clone(),
    );

    // 1. Sem dados (0 blocos) => não devido
    let st0 = services.get_backup_status(TZ_SP).await.expect("st0");
    assert!(!st0.reminder_due);
    assert_eq!(st0.last_backup_at, None);
    assert_eq!(st0.days_since_backup, None);

    // 2. Com bloco e sem backup => devido
    let student = services
        .create_student(&CreateStudentInput {
            name: "Gabi".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("criar Gabi");
    complete_one_screen_block(&services, &student.id, Track::Addition).await;

    let st1 = services.get_backup_status(TZ_SP).await.expect("st1");
    assert!(st1.reminder_due);
    assert_eq!(st1.days_since_backup, None);

    // Faz backup em 2026-12-01T02:00:00Z (= 2026-11-30 23:00 em UTC-3, 2026-12-01 02:00 em UTC)
    let boundary_unix = 1_796_090_400; // 2026-12-01T02:00:00Z
    clock.set(boundary_unix);
    services
        .export_backup_to(&backup_path)
        .await
        .expect("export");

    // 3. 13 dias depois (2026-12-13 23:00 em UTC-3) => não devido
    clock.set(boundary_unix + 13 * DAY_SECONDS);
    let st13 = services.get_backup_status(TZ_SP).await.expect("st13");
    assert_eq!(st13.days_since_backup, Some(13));
    assert!(!st13.reminder_due);

    // 4. Virada de meia-noite local (+2 horas => 2026-12-14 01:00 em UTC-3 => 14 dias locais!) => devido!
    // Em UTC (fuso 0), ainda seria 2026-12-14 04:00 (13 dias após 2026-12-01 02:00 UTC) => comprova uso do fuso!
    clock.set(boundary_unix + 13 * DAY_SECONDS + 2 * 3600);
    let st14_sp = services.get_backup_status(TZ_SP).await.expect("st14_sp");
    assert_eq!(st14_sp.days_since_backup, Some(14));
    assert!(st14_sp.reminder_due);

    let st13_utc = services.get_backup_status(0).await.expect("st13_utc");
    assert_eq!(st13_utc.days_since_backup, Some(13));
    assert!(!st13_utc.reminder_due);

    // 5. get_storage_info
    let storage = services
        .get_storage_info(&db_path, &log_dir, "0.7.0")
        .await
        .expect("get_storage_info");
    assert_eq!(storage.db_path, db_path.display().to_string());
    assert_eq!(storage.log_dir, log_dir.display().to_string());
    assert!(storage.db_size_bytes > 0);
    assert_eq!(storage.schema_version, CURRENT_MAX_MIGRATION);
    assert_eq!(storage.app_version, "0.7.0");

    // Valida que progresso continua acessível normalmente
    let overview = services.get_progress(&student.id).await.expect("progress");
    assert_eq!(
        overview.tracks[0].current_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );

    close_db_pool(&pool).await;
}

#[tokio::test]
async fn regression_close_db_pool_unmaps_shm_deterministically_and_apply_pending_restore_preserves_uncheckpointed_wal(
) {
    // Parte 1: Fechamento abrupto com dados pendentes somente em `-wal` (sem checkpoint).
    // `apply_pending_restore` deve consolidar `.db + -wal` em `.pre-restore` via VACUUM INTO,
    // preservando 100% dos dados anteriores sem corromper `.pre-restore`.
    let live_dir = TempDirGuard::new("sigbus_reg_wal_live");
    let live_db = live_dir.path().join("degrau.db");
    let backup_one = live_dir.path().join("backup-one.db");
    let crash_dir = TempDirGuard::new("sigbus_reg_wal_crash");
    let crash_db = crash_dir.path().join("degrau.db");

    {
        let pool = init_db(&live_db).await.expect("init live db");
        let services = CoreServices::with_seed_and_clock(
            SqliteStore::with_db_path(pool.clone(), live_db.clone()).into_bundle(),
            Arc::new(FixedSeedSource::stepping(600)),
            Arc::new(FixedClock::new(BASE_UNIX)),
        );
        services
            .create_student(&CreateStudentInput {
                name: "Primeiro".to_string(),
                birth_year: Some(2016),
            })
            .await
            .expect("criar Primeiro");
        services
            .export_backup_to(&backup_one)
            .await
            .expect("export backup_one");

        // Mantém leitor ativo para impedir auto-checkpoint enquanto gravamos o 2º aluno no `-wal`
        let mut reader_tx = pool.begin().await.expect("begin reader tx");
        let _: i64 = degrau_store_sqlite::sqlx::query_scalar("SELECT COUNT(*) FROM student")
            .fetch_one(&mut *reader_tx)
            .await
            .expect("reader count");

        services
            .create_student(&CreateStudentInput {
                name: "SegundoNoWal".to_string(),
                birth_year: Some(2015),
            })
            .await
            .expect("criar SegundoNoWal");

        // Copia `.db` e `-wal` enquanto o 2º aluno está apenas no WAL (simulando fechamento abrupto)
        assert!(
            wal_path(&live_db).exists()
                && std::fs::metadata(wal_path(&live_db)).unwrap().len() > 32,
            "-wal deve conter frames pendentes"
        );
        std::fs::copy(&live_db, &crash_db).expect("copiar db crash");
        std::fs::copy(wal_path(&live_db), wal_path(&crash_db)).expect("copiar wal crash");

        reader_tx.rollback().await.expect("rollback reader");
        close_db_pool(&pool).await;
    }

    std::fs::copy(&backup_one, restore_pending_path(&crash_db)).expect("stage backup_one");
    let outcome = apply_pending_restore(&crash_db)
        .await
        .expect("apply_pending_restore com WAL pendente");
    assert_eq!(outcome, RestoreOutcome::Applied);
    assert!(!wal_path(&crash_db).exists());
    assert!(!shm_path(&crash_db).exists());

    let pre_info = inspect_sqlite_backup(&pre_restore_path(&crash_db))
        .await
        .expect(".pre-restore consolidado deve ser 100% válido");
    assert_eq!(
        pre_info.students_count, 2,
        ".pre-restore deve preservar também o aluno gravado apenas no -wal"
    );

    let restored_info = inspect_sqlite_backup(&crash_db)
        .await
        .expect("banco restaurado deve ser válido");
    assert_eq!(restored_info.students_count, 1);

    // Parte 2: 25 ciclos consecutivos de WAL + close_db_pool + truncamento imediato de -wal/-shm
    // (reproduzia SIGBUS no Linux e ERROR_USER_MAPPED_FILE no Windows com pool.close() puro).
    let loop_dir = TempDirGuard::new("sigbus_reg_loop");
    let loop_db = loop_dir.path().join("degrau.db");
    for i in 0..25_u32 {
        let pool = init_db(&loop_db).await.expect("init loop db");
        let services = CoreServices::with_seed_and_clock(
            SqliteStore::with_db_path(pool.clone(), loop_db.clone()).into_bundle(),
            Arc::new(FixedSeedSource::stepping(700 + u64::from(i))),
            Arc::new(FixedClock::new(BASE_UNIX + i64::from(i) * 60)),
        );
        services
            .set_setting(SETTING_LAST_BACKUP_AT, &format!("2026-12-01T12:{i:02}:00Z"))
            .await
            .expect("write setting");
        let _ = services
            .get_setting(SETTING_LAST_BACKUP_AT)
            .await
            .expect("read setting");

        close_db_pool(&pool).await;
        assert_eq!(pool.size(), 0, "ciclo {i}: pool.size() deve ser 0");

        std::fs::write(wal_path(&loop_db), b"wal-antigo").expect("truncar wal imediato");
        std::fs::write(shm_path(&loop_db), b"shm-antigo").expect("truncar shm imediato");
        let _ = std::fs::remove_file(wal_path(&loop_db));
        let _ = std::fs::remove_file(shm_path(&loop_db));
    }
}

#[tokio::test]
async fn compatibility_legacy_v4_backup_fixture_restores_and_roundtrips_row_by_row_with_new_code() {
    // Fixture binária sintética (schema v4) gerada pelo código ANTERIOR à correção (mesmo formato 0.12.0–0.14.0).
    let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("backup-v4-legacy-synthetic.bin");
    assert!(
        fixture_path.is_file(),
        "fixture sintética v4 ausente em {}",
        fixture_path.display()
    );

    let dir = TempDirGuard::new("compat_v4_legacy");
    let legacy_copy = dir.path().join("legacy-v4-backup.db");
    std::fs::copy(&fixture_path, &legacy_copy).expect("copiar fixture v4");

    // 1. Inspeção da fixture legada pelo código novo
    let legacy_info = inspect_sqlite_backup(&legacy_copy)
        .await
        .expect("backup v4 gerado pelo código anterior deve passar na inspeção");
    assert_eq!(legacy_info.schema_version, 4);
    assert_eq!(legacy_info.students_count, 1);
    assert_eq!(legacy_info.blocks_count, 1);
    assert_eq!(legacy_info.worksheets_count, 1);

    // 2. Stage + apply_pending_restore + init_db (migração) + leitura íntegra dos dados sintéticos
    let restored_db = dir.path().join("degrau-restored.db");
    degrau_store_sqlite::stage_pending_restore(&legacy_copy, &restored_db)
        .await
        .expect("stage_pending_restore da fixture v4");
    let outcome = apply_pending_restore(&restored_db)
        .await
        .expect("apply_pending_restore da fixture v4");
    assert_eq!(outcome, RestoreOutcome::Applied);

    let restored_pool = init_db(&restored_db)
        .await
        .expect("init_db após restaurar fixture v4");
    let restored_services = CoreServices::with_seed_and_clock(
        SqliteStore::with_db_path(restored_pool.clone(), restored_db.clone()).into_bundle(),
        Arc::new(FixedSeedSource::stepping(950)),
        Arc::new(FixedClock::new(BASE_UNIX)),
    );

    let students = restored_services
        .list_students()
        .await
        .expect("listar alunos restaurados");
    assert_eq!(students.len(), 1);
    assert_eq!(students[0].name, "SinteticoV4");
    let current = restored_services
        .get_current_student()
        .await
        .expect("aluno atual")
        .expect("aluno atual definido");
    assert_eq!(current.id, students[0].id);

    let progress = restored_services
        .get_progress(&students[0].id)
        .await
        .expect("progresso restaurado");
    assert_eq!(
        progress.tracks[0].current_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    let worksheets = restored_services
        .list_worksheets(&students[0].id, None)
        .await
        .expect("folhas restauradas");
    assert_eq!(worksheets.len(), 1);

    // Captura linha a linha das 6 tabelas após restauração da fixture legada
    let orig_students = snapshot_table_rows(
        &restored_pool,
        "student",
        "id, name, birth_year, active, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_progress = snapshot_table_rows(
        &restored_pool,
        "student_progress",
        "id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_sessions = snapshot_table_rows(
        &restored_pool,
        "session",
        "id, student_id, started_at, ended_at, origin, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_blocks = snapshot_table_rows(
        &restored_pool,
        "block_result",
        "id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_attempts = snapshot_table_rows(
        &restored_pool,
        "attempt",
        "id, block_result_id, student_id, stage_id, origin, position, prompt, expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at, deleted_at",
    )
    .await;
    let orig_worksheets = snapshot_table_rows(
        &restored_pool,
        "worksheet",
        "id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at",
    )
    .await;
    assert_eq!(orig_attempts.len(), 20);

    // 3. Novo backup gerado pelo código novo -> inspeção -> restauração -> comparação linha a linha
    let new_backup_path = dir.path().join("new-code-backup.db");
    let exported = restored_services
        .export_backup_to(&new_backup_path)
        .await
        .expect("export_backup_to pelo código novo");
    assert!(exported.size_bytes > 0);
    close_db_pool(&restored_pool).await;

    let new_info = inspect_sqlite_backup(&new_backup_path)
        .await
        .expect("backup gerado pelo código novo deve passar na inspeção");
    assert_eq!(new_info.schema_version, CURRENT_MAX_MIGRATION);
    assert_eq!(new_info.students_count, 1);
    assert_eq!(new_info.blocks_count, 1);
    assert_eq!(new_info.worksheets_count, 1);

    let roundtrip_dir = TempDirGuard::new("compat_v4_roundtrip");
    let roundtrip_db = roundtrip_dir.path().join("degrau-rt.db");
    degrau_store_sqlite::stage_pending_restore(&new_backup_path, &roundtrip_db)
        .await
        .expect("stage roundtrip");
    assert_eq!(
        apply_pending_restore(&roundtrip_db)
            .await
            .expect("apply roundtrip"),
        RestoreOutcome::Applied
    );
    let rt_pool = init_db(&roundtrip_db).await.expect("init roundtrip");
    assert_eq!(
        snapshot_table_rows(
            &rt_pool,
            "student",
            "id, name, birth_year, active, created_at, updated_at, deleted_at",
        )
        .await,
        orig_students
    );
    assert_eq!(
        snapshot_table_rows(
            &rt_pool,
            "student_progress",
            "id, student_id, track, current_stage_id, consecutive_approvals, time_goal_tightened, placed_by_placement, created_at, updated_at, deleted_at",
        )
        .await,
        orig_progress
    );
    assert_eq!(
        snapshot_table_rows(
            &rt_pool,
            "session",
            "id, student_id, started_at, ended_at, origin, created_at, updated_at, deleted_at",
        )
        .await,
        orig_sessions
    );
    assert_eq!(
        snapshot_table_rows(
            &rt_pool,
            "block_result",
            "id, student_id, track, stage_id, origin, session_id, worksheet_id, seed, question_count, correct_count, total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at, deleted_at",
        )
        .await,
        orig_blocks
    );
    assert_eq!(
        snapshot_table_rows(
            &rt_pool,
            "attempt",
            "id, block_result_id, student_id, stage_id, origin, position, prompt, expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at, deleted_at",
        )
        .await,
        orig_attempts
    );
    assert_eq!(
        snapshot_table_rows(
            &rt_pool,
            "worksheet",
            "id, short_code, student_id, track, stage_id, kind, question_count, seed, engine_version, items_json, status, printed_count, graded_at, total_seconds, created_at, updated_at, deleted_at",
        )
        .await,
        orig_worksheets
    );
    close_db_pool(&rt_pool).await;
}
