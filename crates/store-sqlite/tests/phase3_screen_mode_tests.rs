use async_trait::async_trait;
use degrau_core::{
    generate_block, rounded_total_seconds_from_ms, AttemptRecord, AuditStore, BlockResultRecord,
    BlockStore, CoreError, CoreServices, CreateStudentInput, FixedSeedSource, Outcome,
    ProgressStore, Result, SessionStore, SettingStore, StageId, StoreBundle, StudentStore,
    SubmittedAnswerInput, Track, TransactionManager, TxStoreBundle, WorksheetStore,
    MAX_QUESTION_ELAPSED_MS,
};

const TEST_TZ_OFFSET: i32 = -180;
use degrau_store_sqlite::{init_db, init_memory_db, DbPool, SqliteExecutor, SqliteStore};
use std::sync::Arc;
use uuid::Uuid;

fn solve_prompt_for_test(prompt: &str) -> String {
    let parts: Vec<&str> = prompt.split(' ').collect();
    let a: i64 = parts[0].parse().expect("left operand");
    let b: i64 = parts[2].parse().expect("right operand");
    match parts[1] {
        "+" => (a + b).to_string(),
        "\u{2212}" => (a - b).to_string(),
        "\u{00D7}" => (a * b).to_string(),
        "\u{00F7}" => {
            let q = a / b;
            let r = a % b;
            if r == 0 {
                q.to_string()
            } else {
                format!("{q} r {r}")
            }
        }
        other => panic!("operador inesperado: {other}"),
    }
}

async fn make_services(seed: u64) -> CoreServices {
    let pool = init_memory_db().await.expect("init_memory_db");
    let bundle = SqliteStore::new(pool).into_bundle();
    CoreServices::with_seed_source(bundle, Arc::new(FixedSeedSource::stepping(seed)))
}

#[tokio::test]
async fn perfect_block_advances_and_persists_without_leaking_answers_in_start_dto() {
    let services = make_services(42).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Lucas".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create_student");

    let started = services
        .start_block(&student.id, Track::Addition, TEST_TZ_OFFSET)
        .await
        .expect("start_block");
    assert_eq!(started.question_count, 20);
    assert_eq!(started.questions.len(), 20);
    assert_eq!(
        started.stage_id,
        StageId::new(Track::Addition, 1).expect("add.01")
    );

    // DTO serializado de start_block NUNCA pode vazar gabarito nem tags
    let serialized = serde_json::to_string(&started).expect("serialize started");
    assert!(!serialized.contains("\"answer\""));
    assert!(!serialized.contains("expected_answer"));
    assert!(!serialized.contains("error_tags"));

    let answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt_for_test(&q.prompt),
            elapsed_ms: 4_000,
        })
        .collect();

    let submitted = services
        .submit_block(&started.block_id, &answers)
        .await
        .expect("submit_block");
    assert_eq!(submitted.evaluation.outcome, Outcome::Advance);
    assert_eq!(submitted.evaluation.accuracy_percent, 100);
    assert_eq!(
        submitted.evaluation.next_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    assert!(submitted.review.is_empty());

    let overview = services
        .get_progress(&student.id)
        .await
        .expect("get_progress");
    let add = overview
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .expect("addition track");
    assert_eq!(
        add.current_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    assert_eq!(add.consecutive_approvals, 1);
    assert!(!add.time_goal_tightened);
    assert_eq!(add.last_block.as_ref().expect("last_block").seed, "42");
}

#[tokio::test]
async fn regress_15_of_20_and_three_advances_tighten_and_slow_block_repeats() {
    let services = make_services(100).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Bia".to_string(),
            birth_year: None,
        })
        .await
        .expect("create_student");

    // 3 avanços seguidos (01 -> 02 -> 03 -> 04) ligam time_goal_tightened = true
    for expected_next in 2..=4_u8 {
        let started = services
            .start_block(&student.id, Track::Addition, TEST_TZ_OFFSET)
            .await
            .expect("start");
        let answers: Vec<SubmittedAnswerInput> = started
            .questions
            .iter()
            .map(|q| SubmittedAnswerInput {
                position: q.position,
                given_answer: solve_prompt_for_test(&q.prompt),
                elapsed_ms: 3_000,
            })
            .collect();
        let sub = services
            .submit_block(&started.block_id, &answers)
            .await
            .expect("submit");
        assert_eq!(sub.evaluation.outcome, Outcome::Advance);
        assert_eq!(
            sub.evaluation.next_stage,
            StageId::new(Track::Addition, expected_next).expect("stage")
        );
    }

    let after_three = services
        .get_progress(&student.id)
        .await
        .expect("progress after 3");
    let add = after_three
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .expect("add");
    assert_eq!(add.consecutive_approvals, 3);
    assert!(add.time_goal_tightened);

    // Em addition.04 com tightened = true, meta é 10s/q (200s no bloco).
    // 20/20 mas 11_000 ms/q (220s) => Repeat!
    let slow_started = services
        .start_block(&student.id, Track::Addition, TEST_TZ_OFFSET)
        .await
        .expect("start slow");
    let slow_answers: Vec<SubmittedAnswerInput> = slow_started
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt_for_test(&q.prompt),
            elapsed_ms: 11_000,
        })
        .collect();
    let slow_sub = services
        .submit_block(&slow_started.block_id, &slow_answers)
        .await
        .expect("submit slow");
    assert_eq!(slow_sub.evaluation.goal_seconds, 10);
    assert_eq!(slow_sub.evaluation.outcome, Outcome::Repeat);
    assert_eq!(slow_sub.evaluation.new_state.consecutive_approvals, 0);
    assert!(slow_sub.evaluation.new_state.time_goal_tightened);

    let slow_blocks = services
        .stores
        .blocks
        .list_recent_blocks(&student.id, Some(Track::Addition), 1)
        .await
        .expect("slow block persisted");
    assert_eq!(slow_blocks[0].outcome, Outcome::Repeat);

    // Agora 15/20 (4 vazias + 1 só espaços) => Regress de 04 para 03, desliga tightened e grava error_tag nas erradas
    let reg_started = services
        .start_block(&student.id, Track::Addition, TEST_TZ_OFFSET)
        .await
        .expect("start reg");
    let reg_answers: Vec<SubmittedAnswerInput> = reg_started
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| SubmittedAnswerInput {
            position: q.position,
            given_answer: if i < 15 {
                solve_prompt_for_test(&q.prompt)
            } else if i == 19 {
                "   ".to_string() // Somente espaços também conta como errada
            } else {
                String::new() // Pulada/vazia conta como errada
            },
            elapsed_ms: 4_000,
        })
        .collect();
    let reg_sub = services
        .submit_block(&reg_started.block_id, &reg_answers)
        .await
        .expect("submit reg");
    assert_eq!(reg_sub.evaluation.outcome, Outcome::Regress);
    assert_eq!(
        reg_sub.evaluation.next_stage,
        StageId::new(Track::Addition, 3).expect("add.03")
    );
    assert!(!reg_sub.evaluation.new_state.time_goal_tightened);
    assert_eq!(reg_sub.review.len(), 5);

    // Confirma que Regress foi persistido tanto em block_result quanto em student_progress
    let after_reg_progress = services
        .get_progress(&student.id)
        .await
        .expect("progress after regress");
    let add_after_reg = after_reg_progress
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .expect("add after regress");
    assert_eq!(
        add_after_reg.current_stage,
        StageId::new(Track::Addition, 3).expect("add.03")
    );
    assert_eq!(add_after_reg.consecutive_approvals, 0);
    assert!(!add_after_reg.time_goal_tightened);

    // Verifica error_tag gravada nas erradas de addition.04 ("carry") e nula nas certas
    let recent_blocks = services
        .stores
        .blocks
        .list_recent_blocks(&student.id, Some(Track::Addition), 1)
        .await
        .expect("recent");
    assert_eq!(recent_blocks[0].outcome, Outcome::Regress);
    assert_eq!(recent_blocks[0].correct_count, 15);
    let attempts = services
        .stores
        .blocks
        .list_attempts(&recent_blocks[0].id)
        .await
        .expect("attempts");
    assert_eq!(attempts.len(), 20);
    for a in &attempts {
        if a.is_correct {
            assert_eq!(a.error_tag, None);
        } else {
            assert_eq!(a.error_tag.as_deref(), Some("carry"));
        }
    }
}

#[tokio::test]
async fn elapsed_ms_cap_120s_and_half_up_rounding() {
    // Arredondamento: (soma_ms + 500) / 1000
    assert_eq!(rounded_total_seconds_from_ms(1_499), 1);
    assert_eq!(rounded_total_seconds_from_ms(1_500), 2);
    assert_eq!(rounded_total_seconds_from_ms(240_499), 240);
    assert_eq!(rounded_total_seconds_from_ms(240_500), 241);

    let services = make_services(7).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Caio".to_string(),
            birth_year: Some(2014),
        })
        .await
        .expect("create_student");

    // 1 questão ociosa por 900_000 ms (limitada a 120_000 ms) + 19 questões de 5_000 ms (95_000 ms)
    // Soma capped = 215_000 ms => 215s <= 240s (meta 12s * 20) => Advance!
    let started = services
        .start_block(&student.id, Track::Addition, TEST_TZ_OFFSET)
        .await
        .expect("start");
    let answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt_for_test(&q.prompt),
            elapsed_ms: if i == 0 { 900_000 } else { 5_000 },
        })
        .collect();
    let sub = services
        .submit_block(&started.block_id, &answers)
        .await
        .expect("submit");
    assert_eq!(sub.evaluation.outcome, Outcome::Advance);

    let blocks = services
        .stores
        .blocks
        .list_recent_blocks(&student.id, Some(Track::Addition), 1)
        .await
        .expect("blocks");
    assert_eq!(blocks[0].total_seconds, 215);

    let attempts = services
        .stores
        .blocks
        .list_attempts(&blocks[0].id)
        .await
        .expect("attempts");
    assert_eq!(attempts[0].elapsed_ms, Some(MAX_QUESTION_ELAPSED_MS));
    assert_eq!(attempts[1].elapsed_ms, Some(5_000));

    // Validação ponta a ponta do arredondamento (soma_ms + 500) / 1000 no submit_block:
    // 19 * 5_000 ms + 5_500 ms = 100_500 ms => (100_500 + 500) / 1000 = 101s
    let started_round = services
        .start_block(&student.id, Track::Subtraction, TEST_TZ_OFFSET)
        .await
        .expect("start round");
    let round_answers: Vec<SubmittedAnswerInput> = started_round
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt_for_test(&q.prompt),
            elapsed_ms: if i == 0 { 5_500 } else { 5_000 },
        })
        .collect();
    services
        .submit_block(&started_round.block_id, &round_answers)
        .await
        .expect("submit round");
    let sub_blocks = services
        .stores
        .blocks
        .list_recent_blocks(&student.id, Some(Track::Subtraction), 1)
        .await
        .expect("sub_blocks");
    assert_eq!(sub_blocks[0].total_seconds, 101);
}

#[tokio::test]
async fn invalid_submissions_double_submit_and_deleted_student_write_nothing() {
    let services = make_services(55).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Duda".to_string(),
            birth_year: None,
        })
        .await
        .expect("create_student");

    let started = services
        .start_block(&student.id, Track::Subtraction, TEST_TZ_OFFSET)
        .await
        .expect("start");

    let valid_answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt_for_test(&q.prompt),
            elapsed_ms: 2_000,
        })
        .collect();

    // 1) 19 respostas => Validation, nada gravado
    let err19 = services
        .submit_block(&started.block_id, &valid_answers[..19])
        .await;
    assert!(matches!(err19, Err(CoreError::Validation(_))));

    // 2) Posição duplicada => Validation, nada gravado
    let mut dup_answers = valid_answers.clone();
    dup_answers[19].position = 1;
    let err_dup = services.submit_block(&started.block_id, &dup_answers).await;
    assert!(matches!(err_dup, Err(CoreError::Validation(_))));

    // 3) block_id desconhecido => NotFound, nada gravado
    let err_unknown = services
        .submit_block(&Uuid::now_v7().to_string(), &valid_answers)
        .await;
    assert!(matches!(err_unknown, Err(CoreError::NotFound(_))));

    // NADA foi gravado até agora
    assert!(services
        .stores
        .blocks
        .list_recent_blocks(&student.id, None, 10)
        .await
        .expect("recent")
        .is_empty());

    // 4) Submissão válida funciona, e submit duplo falha sem gravar segundo bloco
    services
        .submit_block(&started.block_id, &valid_answers)
        .await
        .expect("first valid submit");
    let err_double = services
        .submit_block(&started.block_id, &valid_answers)
        .await;
    assert!(matches!(err_double, Err(CoreError::NotFound(_))));
    assert_eq!(
        services
            .stores
            .blocks
            .list_recent_blocks(&student.id, None, 10)
            .await
            .expect("recent after valid")
            .len(),
        1
    );

    // 5) Aluno inexistente ou excluído (soft-delete) => erro
    assert!(matches!(
        services
            .start_block(&Uuid::now_v7().to_string(), Track::Addition, TEST_TZ_OFFSET)
            .await,
        Err(CoreError::NotFound(_))
    ));
    services
        .stores
        .students
        .soft_delete(&student.id, "2026-12-03T12:00:00Z")
        .await
        .expect("soft_delete");
    assert!(matches!(
        services
            .start_block(&student.id, Track::Addition, TEST_TZ_OFFSET)
            .await,
        Err(CoreError::NotFound(_))
    ));
}

/// Wrapper de BlockStore que executa `insert_block_result` na MESMA transação SQLite
/// e falha propositalmente ao inserir o 10º attempt, provando rollback atômico imediato.
struct FailingAttemptsBlockStore {
    tx_store: Arc<SqliteStore>,
}

#[async_trait]
impl BlockStore for FailingAttemptsBlockStore {
    async fn insert_block_result(&self, result: &BlockResultRecord) -> Result<BlockResultRecord> {
        self.tx_store.insert_block_result(result).await
    }

    async fn insert_attempts(&self, attempts: &[AttemptRecord]) -> Result<()> {
        if attempts.len() >= 9 {
            self.tx_store.insert_attempts(&attempts[..9]).await?;
        }
        Err(CoreError::Database(
            "Falha injetada no 10º attempt".to_string(),
        ))
    }

    async fn list_recent_blocks(
        &self,
        student_id: &str,
        track: Option<Track>,
        limit: u32,
    ) -> Result<Vec<BlockResultRecord>> {
        self.tx_store
            .list_recent_blocks(student_id, track, limit)
            .await
    }

    async fn list_all_by_student(&self, student_id: &str) -> Result<Vec<BlockResultRecord>> {
        self.tx_store.list_all_by_student(student_id).await
    }

    async fn list_attempts(&self, block_result_id: &str) -> Result<Vec<AttemptRecord>> {
        self.tx_store.list_attempts(block_result_id).await
    }

    async fn count_all(&self) -> Result<u64> {
        self.tx_store.count_all().await
    }
}

struct FailingTxBundle {
    tx: Arc<
        tokio::sync::Mutex<
            Option<
                degrau_store_sqlite::sqlx::Transaction<'static, degrau_store_sqlite::sqlx::Sqlite>,
            >,
        >,
    >,
    tx_store: Arc<SqliteStore>,
    failing_blocks: FailingAttemptsBlockStore,
}

#[async_trait]
impl TxStoreBundle for FailingTxBundle {
    fn students(&self) -> &dyn StudentStore {
        self.tx_store.as_ref()
    }
    fn settings(&self) -> &dyn SettingStore {
        self.tx_store.as_ref()
    }
    fn audit(&self) -> &dyn AuditStore {
        self.tx_store.as_ref()
    }
    fn progress(&self) -> &dyn ProgressStore {
        self.tx_store.as_ref()
    }
    fn blocks(&self) -> &dyn BlockStore {
        &self.failing_blocks
    }
    fn sessions(&self) -> &dyn SessionStore {
        self.tx_store.as_ref()
    }
    fn worksheets(&self) -> &dyn WorksheetStore {
        self.tx_store.as_ref()
    }
    async fn commit(self: Box<Self>) -> Result<()> {
        let mut guard = self.tx.lock().await;
        if let Some(tx) = guard.take() {
            tx.commit()
                .await
                .map_err(|e| CoreError::Database(e.to_string()))?;
        }
        Ok(())
    }
    async fn rollback(self: Box<Self>) -> Result<()> {
        let mut guard = self.tx.lock().await;
        if let Some(tx) = guard.take() {
            tx.rollback()
                .await
                .map_err(|e| CoreError::Database(e.to_string()))?;
        }
        Ok(())
    }
}

struct FailingTxManager {
    pool: DbPool,
}

#[async_trait]
impl TransactionManager for FailingTxManager {
    async fn begin_transaction(&self) -> Result<Box<dyn TxStoreBundle>> {
        let tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|e| CoreError::Database(e.to_string()))?;
        let tx_mutex = Arc::new(tokio::sync::Mutex::new(Some(tx)));
        let tx_store = Arc::new(SqliteStore::from_executor(SqliteExecutor::Tx(
            tx_mutex.clone(),
        )));
        Ok(Box::new(FailingTxBundle {
            tx: tx_mutex,
            tx_store: tx_store.clone(),
            failing_blocks: FailingAttemptsBlockStore { tx_store },
        }))
    }
}

#[tokio::test]
async fn injected_failure_mid_submit_rolls_back_everything() {
    let pool = init_memory_db().await.expect("init_memory_db");
    let real_bundle = SqliteStore::new(pool.clone()).into_bundle();
    let failing_bundle = StoreBundle {
        students: real_bundle.students.clone(),
        settings: real_bundle.settings.clone(),
        audit: real_bundle.audit.clone(),
        progress: real_bundle.progress.clone(),
        blocks: real_bundle.blocks.clone(),
        sessions: real_bundle.sessions.clone(),
        worksheets: real_bundle.worksheets.clone(),
        backup: real_bundle.backup.clone(),
        reports: real_bundle.reports.clone(),
        tx_manager: Some(Arc::new(FailingTxManager { pool })),
    };

    let services =
        CoreServices::with_seed_source(failing_bundle, Arc::new(FixedSeedSource::constant(123)));
    let student = services
        .create_student(&CreateStudentInput {
            name: "Eva".to_string(),
            birth_year: None,
        })
        .await
        .expect("create_student");

    let started = services
        .start_block(&student.id, Track::Multiplication, TEST_TZ_OFFSET)
        .await
        .expect("start");
    let answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt_for_test(&q.prompt),
            elapsed_ms: 2_000,
        })
        .collect();

    let err = services.submit_block(&started.block_id, &answers).await;
    assert!(err.is_err());

    // Garante rollback integral: zero block_result e zero progresso gravado
    assert!(real_bundle
        .blocks
        .list_recent_blocks(&student.id, None, 10)
        .await
        .expect("recent")
        .is_empty());
    assert!(real_bundle
        .progress
        .get_by_student_and_track(&student.id, Track::Multiplication)
        .await
        .expect("prog")
        .is_none());
}

#[tokio::test]
async fn persistence_survives_closing_and_reopening_sqlite_file() {
    let temp_dir = std::env::temp_dir().join(format!("degrau_persist_test_{}", Uuid::now_v7()));
    std::fs::create_dir_all(&temp_dir).expect("create temp dir");
    let db_path = temp_dir.join("degrau.db");

    let student_id;
    let seed = 777_u64;
    let expected_stage = StageId::new(Track::Division, 1).expect("div.01");
    let expected_questions = generate_block(&expected_stage, seed, 20).expect("gen");

    // Sessão 1: cria aluno, inicia e submete bloco, depois fecha o pool SQLite
    {
        let pool = init_db(&db_path).await.expect("init_db 1");
        let bundle = SqliteStore::new(pool.clone()).into_bundle();
        let services =
            CoreServices::with_seed_source(bundle, Arc::new(FixedSeedSource::constant(seed)));

        let student = services
            .create_student(&CreateStudentInput {
                name: "Gabriel".to_string(),
                birth_year: Some(2015),
            })
            .await
            .expect("create_student");
        student_id = student.id.clone();

        let started = services
            .start_block(&student_id, Track::Division, TEST_TZ_OFFSET)
            .await
            .expect("start");
        let answers: Vec<SubmittedAnswerInput> = started
            .questions
            .iter()
            .map(|q| SubmittedAnswerInput {
                position: q.position,
                given_answer: solve_prompt_for_test(&q.prompt),
                elapsed_ms: 3_500,
            })
            .collect();
        let sub = services
            .submit_block(&started.block_id, &answers)
            .await
            .expect("submit");
        assert_eq!(sub.evaluation.outcome, Outcome::Advance);

        pool.close().await;
    }

    // Sessão 2: reabre o arquivo SQLite e valida integridade de progress, block_result e 20 attempts
    {
        let pool = init_db(&db_path).await.expect("init_db 2");
        let bundle = SqliteStore::new(pool.clone()).into_bundle();
        let services = CoreServices::new(bundle.clone());

        let overview = services
            .get_progress(&student_id)
            .await
            .expect("get_progress after reopen");
        let div = overview
            .tracks
            .iter()
            .find(|t| t.track == Track::Division)
            .expect("division");
        assert_eq!(
            div.current_stage,
            StageId::new(Track::Division, 2).expect("div.02")
        );
        assert_eq!(div.consecutive_approvals, 1);

        let last_block = div.last_block.as_ref().expect("persisted last_block");
        assert_eq!(last_block.seed, seed.to_string());
        assert_eq!(last_block.correct_count, 20);
        assert_eq!(last_block.total_seconds, 70);

        let attempts = bundle
            .blocks
            .list_attempts(&last_block.id)
            .await
            .expect("persisted attempts");
        assert_eq!(attempts.len(), 20);
        for (i, att) in attempts.iter().enumerate() {
            assert_eq!(att.position, (i + 1) as u32);
            assert_eq!(att.prompt, expected_questions[i].prompt);
            assert!(att.is_correct);
            assert_eq!(att.elapsed_ms, Some(3_500));
        }

        pool.close().await;
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}
