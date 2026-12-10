use degrau_core::{
    placement_grading_setting_key, CoreError, CoreServices, CreateStudentInput, FixedClock,
    FixedSeedSource, GradeAnswerItem, GradeMarkItem, GradeSubmission, PlacementItemStatus, StageId,
    Track,
};
use degrau_store_sqlite::{
    apply_pending_restore, close_db_pool, init_db, init_memory_db, sqlx, SqliteStore,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};
use uuid::Uuid;

const DAY0_NOON: i64 = 1_796_256_000 + 15 * 3600;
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
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

async fn make_memory_env(
    seed: u64,
) -> (CoreServices, Arc<FixedClock>, degrau_store_sqlite::DbPool) {
    let pool = init_memory_db().await.expect("init_memory_db");
    let bundle = SqliteStore::new(pool.clone()).into_bundle();
    let clock = Arc::new(FixedClock::new(DAY0_NOON));
    let services = CoreServices::with_seed_and_clock(
        bundle,
        Arc::new(FixedSeedSource::stepping(seed)),
        clock.clone(),
    );
    (services, clock, pool)
}

#[derive(Clone, Default)]
struct LogCapture {
    entries: Arc<Mutex<Vec<String>>>,
}

impl LogCapture {
    fn snapshot(&self) -> Vec<String> {
        self.entries.lock().expect("lock").clone()
    }
}

struct FieldCollector {
    buf: String,
}

impl Visit for FieldCollector {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.buf.push_str(&format!("{}={:?};", field.name(), value));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.buf.push_str(&format!("{}={};", field.name(), value));
    }
}

impl Subscriber for LogCapture {
    fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut collector = FieldCollector { buf: String::new() };
        event.record(&mut collector);
        self.entries.lock().expect("lock").push(collector.buf);
    }

    fn enter(&self, _span: &Id) {}
    fn exit(&self, _span: &Id) {}
}

#[tokio::test]
async fn grade_placement_answers_and_marks_with_stop_here_persist_statuses_and_join_snapshot() {
    let (services, clock, pool) = make_memory_env(1701).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Bernardo".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("create student");

    // 1) Modo Digitar (answers) com "Parou aqui" na questão 6 (etapa 1: 4/4, etapa 2: Q5 certa, Q6 errada, Q7..Q36 não feitas)
    let ws_ans = services
        .create_placement_worksheet(&student.id, Track::Addition)
        .await
        .expect("create placement addition");
    let key_ans = services
        .get_answer_key(&ws_ans.worksheet_id)
        .await
        .expect("answer key");
    assert_eq!(key_ans.items.len(), 36);

    let answers: Vec<GradeAnswerItem> = key_ans
        .items
        .iter()
        .map(|it| GradeAnswerItem {
            position: it.position,
            given_answer: if it.position <= 5 {
                it.expected_display.clone()
            } else if it.position == 6 {
                "99999".to_string()
            } else {
                String::new()
            },
        })
        .collect();

    let graded_ans = services
        .grade_placement_worksheet(
            &student.id,
            &ws_ans.worksheet_id,
            &GradeSubmission::Answers { answers },
        )
        .await
        .expect("grade placement answers");
    assert_eq!(
        graded_ans.last_mastered,
        Some(StageId::new(Track::Addition, 1).expect("add.01"))
    );
    assert_eq!(
        graded_ans.placed_stage,
        StageId::new(Track::Addition, 1).expect("add.01")
    );

    // Garante que nenhum block_result nem attempt foi criado pelo nivelamento (ADR-0017)
    let blocks_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM block_result")
        .fetch_one(&pool)
        .await
        .expect("count block_result");
    let attempts_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM attempt")
        .fetch_one(&pool)
        .await
        .expect("count attempt");
    assert_eq!(blocks_count.0, 0);
    assert_eq!(attempts_count.0, 0);

    // Consulta o resultado detalhado juntando snapshot + setting
    let detail_ans = services
        .get_placement_result(&ws_ans.worksheet_id)
        .await
        .expect("get_placement_result answers");
    assert!(detail_ans.details_available);
    assert_eq!(detail_ans.worksheet_id, ws_ans.worksheet_id);
    assert_eq!(detail_ans.short_code, ws_ans.short_code);
    assert_eq!(detail_ans.track, Track::Addition);
    assert_eq!(detail_ans.mode.as_deref(), Some("answers"));
    assert_eq!(detail_ans.placed_stage, graded_ans.placed_stage);
    assert_eq!(detail_ans.last_mastered, graded_ans.last_mastered);
    assert_eq!(detail_ans.not_done_count, 30);
    assert_eq!(detail_ans.stages.len(), 9);
    assert_eq!(detail_ans.items.len(), 36);

    // Etapa 1: 4/4, answered 4, mastered true
    assert_eq!(detail_ans.stages[0].correct, 4);
    assert_eq!(detail_ans.stages[0].answered, 4);
    assert_eq!(detail_ans.stages[0].total, 4);
    assert!(detail_ans.stages[0].mastered);
    // Etapa 2: 1/4, answered 2, mastered false
    assert_eq!(detail_ans.stages[1].correct, 1);
    assert_eq!(detail_ans.stages[1].answered, 2);
    assert_eq!(detail_ans.stages[1].total, 4);
    assert!(!detail_ans.stages[1].mastered);
    // Etapas 3..9: 0/4, answered 0, mastered false
    for st in &detail_ans.stages[2..] {
        assert_eq!(st.correct, 0);
        assert_eq!(st.answered, 0);
        assert!(!st.mastered);
    }

    // Itens: Q1..Q5 correct com given_answer, Q6 wrong com given_answer="99999", Q7..Q36 not_done sem given_answer
    for item in &detail_ans.items[0..5] {
        assert_eq!(item.status, PlacementItemStatus::Correct);
        assert!(item.given_answer.is_some());
        assert!(!item.prompt.is_empty());
        assert!(!item.expected_display.is_empty());
    }
    assert_eq!(detail_ans.items[5].status, PlacementItemStatus::Wrong);
    assert_eq!(detail_ans.items[5].given_answer.as_deref(), Some("99999"));
    for item in &detail_ans.items[6..] {
        assert_eq!(item.status, PlacementItemStatus::NotDone);
        assert_eq!(item.given_answer, None);
    }

    // Garante que o JSON em setting NÃO duplica prompts nem expected_display
    let raw_setting = services
        .stores
        .settings
        .get(&placement_grading_setting_key(&ws_ans.worksheet_id))
        .await
        .expect("get setting")
        .expect("setting exists");
    assert!(!raw_setting.setting_value.contains("expected_display"));
    assert!(!raw_setting.setting_value.contains("\"prompt\""));

    // 2) Modo Marcar (marks) com "Parou aqui" (not_done: true) em Subtração
    clock.advance_seconds(120);
    let ws_marks = services
        .create_placement_worksheet(&student.id, Track::Subtraction)
        .await
        .expect("create placement subtraction");
    let marks: Vec<GradeMarkItem> = (1..=36_u32)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos <= 8 && pos != 7, // Etapa 1: 4/4, Etapa 2: 3/4 (Q7 errada), Etapa 3: Q9..Q12 errada/parada
            not_done: pos > 10,            // Parou na Q10 => Q11..Q36 not_done (26 questões)
        })
        .collect();

    let graded_marks = services
        .grade_placement_worksheet(
            &student.id,
            &ws_marks.worksheet_id,
            &GradeSubmission::Marks { marks },
        )
        .await
        .expect("grade placement marks");
    assert_eq!(
        graded_marks.last_mastered,
        Some(StageId::new(Track::Subtraction, 2).expect("sub.02"))
    );
    assert_eq!(
        graded_marks.placed_stage,
        StageId::new(Track::Subtraction, 1).expect("sub.01")
    );

    let detail_marks = services
        .get_placement_result(&ws_marks.worksheet_id)
        .await
        .expect("get_placement_result marks");
    assert!(detail_marks.details_available);
    assert_eq!(detail_marks.mode.as_deref(), Some("marks"));
    assert_eq!(detail_marks.not_done_count, 26);
    assert!(detail_marks.stages[0].mastered);
    assert!(detail_marks.stages[1].mastered);
    assert_eq!(detail_marks.stages[1].correct, 3);
    assert!(!detail_marks.stages[2].mastered);
    assert_eq!(detail_marks.stages[2].answered, 2);
    assert_eq!(detail_marks.items[6].status, PlacementItemStatus::Wrong);
    assert_eq!(detail_marks.items[9].status, PlacementItemStatus::Wrong);
    assert_eq!(detail_marks.items[10].status, PlacementItemStatus::NotDone);
    assert!(detail_marks.items.iter().all(|i| i.given_answer.is_none()));
}

#[tokio::test]
async fn legacy_graded_placement_without_setting_returns_details_available_false_and_progress_omits_details(
) {
    let (services, _clock, pool) = make_memory_env(1702).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Clara".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create student");

    let ws = services
        .create_placement_worksheet(&student.id, Track::Division)
        .await
        .expect("create placement division");
    let marks: Vec<GradeMarkItem> = (1..=20_u32)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos <= 12, // 3 etapas dominadas -> placed division.02
            not_done: false,
        })
        .collect();
    let res = services
        .grade_placement_worksheet(
            &student.id,
            &ws.worksheet_id,
            &GradeSubmission::Marks { marks },
        )
        .await
        .expect("grade placement");
    assert_eq!(
        res.placed_stage,
        StageId::new(Track::Division, 2).expect("div.02")
    );

    // Simula folha corrigida ANTES da existência do recurso removendo a entrada de `setting`
    let key = placement_grading_setting_key(&ws.worksheet_id);
    sqlx::query("DELETE FROM setting WHERE setting_key = ?1")
        .bind(&key)
        .execute(&pool)
        .await
        .expect("delete setting");

    let detail = services
        .get_placement_result(&ws.worksheet_id)
        .await
        .expect("get_placement_result legacy");
    assert!(!detail.details_available);
    assert_eq!(detail.short_code, ws.short_code);
    assert_eq!(detail.track, Track::Division);
    assert_eq!(detail.placed_stage, res.placed_stage);
    assert!(detail.stages.is_empty());
    assert!(detail.items.is_empty());
    assert_eq!(detail.mode, None);

    // Progress indica details_available = false para que a Home omita o link
    let progress = services.get_progress(&student.id).await.expect("progress");
    let div_prog = progress
        .tracks
        .iter()
        .find(|t| t.track == Track::Division)
        .expect("division track");
    let latest = div_prog
        .latest_placement
        .as_ref()
        .expect("latest placement ref");
    assert_eq!(latest.worksheet_id, ws.worksheet_id);
    assert!(!latest.details_available);
}

#[tokio::test]
async fn get_placement_result_returns_typed_errors_for_invalid_worksheets() {
    let (services, _clock, _pool) = make_memory_env(1703).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Mateus".to_string(),
            birth_year: None,
        })
        .await
        .expect("create student");

    // 1. Inexistente => NotFound
    let err_missing = services
        .get_placement_result("ws-nao-existe")
        .await
        .expect_err("missing must fail");
    assert!(matches!(err_missing, CoreError::NotFound(_)));

    // 2. ID vazio => Validation
    let err_empty = services
        .get_placement_result("   ")
        .await
        .expect_err("empty must fail");
    assert!(matches!(err_empty, CoreError::Validation(_)));

    // 3. Nivelamento pendente (não corrigido) => Validation
    let pending_placement = services
        .create_placement_worksheet(&student.id, Track::Addition)
        .await
        .expect("create placement");
    let err_pending = services
        .get_placement_result(&pending_placement.worksheet_id)
        .await
        .expect_err("pending placement must fail");
    assert!(matches!(err_pending, CoreError::Validation(_)));

    // 4. Folha de treino (pendente e corrigida) => Validation
    let practice_list = services
        .create_worksheets(&student.id, Track::Addition, None, 1)
        .await
        .expect("create practice");
    let practice_id = &practice_list[0].worksheet_id;
    let err_practice_pending = services
        .get_placement_result(practice_id)
        .await
        .expect_err("practice pending must fail");
    assert!(matches!(err_practice_pending, CoreError::Validation(_)));

    let marks: Vec<GradeMarkItem> = (1..=20_u32)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: true,
            not_done: false,
        })
        .collect();
    services
        .grade_worksheet(
            &student.id,
            practice_id,
            &GradeSubmission::Marks { marks },
            120,
            TZ_SP,
        )
        .await
        .expect("grade practice");
    let err_practice_graded = services
        .get_placement_result(practice_id)
        .await
        .expect_err("practice graded must fail");
    assert!(matches!(err_practice_graded, CoreError::Validation(_)));
}

#[tokio::test]
async fn overwrite_progress_unchanged_and_dto_isolation_between_students() {
    let (services, clock, _pool) = make_memory_env(1704).await;
    let student_a = services
        .create_student(&CreateStudentInput {
            name: "Alice".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("alice");
    let student_b = services
        .create_student(&CreateStudentInput {
            name: "Bruno".to_string(),
            birth_year: Some(2014),
        })
        .await
        .expect("bruno");

    // Alice faz 1º nivelamento (vai para addition.01) e depois 2º nivelamento (sobrescreve para addition.04)
    let ws_a1 = services
        .create_placement_worksheet(&student_a.id, Track::Addition)
        .await
        .expect("ws a1");
    let marks_a1: Vec<GradeMarkItem> = (1..=36_u32)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos <= 4,
            not_done: pos > 4,
        })
        .collect();
    let res_a1 = services
        .grade_placement_worksheet(
            &student_a.id,
            &ws_a1.worksheet_id,
            &GradeSubmission::Marks { marks: marks_a1 },
        )
        .await
        .expect("grade a1");
    assert_eq!(
        res_a1.placed_stage,
        StageId::new(Track::Addition, 1).expect("add.01")
    );

    clock.advance_seconds(300);
    let ws_a2 = services
        .create_placement_worksheet(&student_a.id, Track::Addition)
        .await
        .expect("ws a2");
    let marks_a2: Vec<GradeMarkItem> = (1..=36_u32)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos <= 20, // 5 etapas dominadas -> placed addition.04
            not_done: false,
        })
        .collect();
    let res_a2 = services
        .grade_placement_worksheet(
            &student_a.id,
            &ws_a2.worksheet_id,
            &GradeSubmission::Marks { marks: marks_a2 },
        )
        .await
        .expect("grade a2");
    assert_eq!(
        res_a2.placed_stage,
        StageId::new(Track::Addition, 4).expect("add.04")
    );

    // Bruno faz nivelamento com resposta sentinela única
    let ws_b = services
        .create_placement_worksheet(&student_b.id, Track::Addition)
        .await
        .expect("ws b");
    let key_b = services
        .get_answer_key(&ws_b.worksheet_id)
        .await
        .expect("key b");
    let sentinel_b = "777888999";
    let answers_b: Vec<GradeAnswerItem> = key_b
        .items
        .iter()
        .map(|it| GradeAnswerItem {
            position: it.position,
            given_answer: if it.position == 1 {
                sentinel_b.to_string()
            } else {
                String::new()
            },
        })
        .collect();
    services
        .grade_placement_worksheet(
            &student_b.id,
            &ws_b.worksheet_id,
            &GradeSubmission::Answers { answers: answers_b },
        )
        .await
        .expect("grade b");

    // DTO de Alice não contém NENHUM dado de Bruno nem de outra folha
    let detail_a2 = services
        .get_placement_result(&ws_a2.worksheet_id)
        .await
        .expect("detail a2");
    let raw_a2 = serde_json::to_string(&detail_a2).expect("serialize a2");
    assert!(!raw_a2.contains(&ws_b.worksheet_id));
    assert!(!raw_a2.contains(&ws_b.short_code));
    assert!(!raw_a2.contains(sentinel_b));
    assert!(!raw_a2.contains(&ws_a1.worksheet_id));
    assert!(!raw_a2.contains(&ws_a1.short_code));
    assert!(!raw_a2.contains(&student_b.id));

    // latest_placement em get_progress e get_student_overview aponta para ws_a2 (o mais recente de Alice)
    let prog_a = services.get_progress(&student_a.id).await.expect("prog a");
    let add_a = prog_a
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .expect("add a");
    assert_eq!(add_a.current_stage, res_a2.placed_stage);
    assert_eq!(
        add_a
            .latest_placement
            .as_ref()
            .map(|p| p.worksheet_id.as_str()),
        Some(ws_a2.worksheet_id.as_str())
    );

    let pin_setup = services
        .setup_parent_pin("1234", "1234")
        .await
        .expect("pin");
    let _ = pin_setup;
    let unlock = services.unlock_parent_panel("1234").await.expect("unlock");
    let ov_a = services
        .get_student_overview(&unlock.token, &student_a.id, 30, TZ_SP)
        .await
        .expect("overview a");
    let ov_add_a = ov_a
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .expect("ov add a");
    assert_eq!(
        ov_add_a
            .latest_placement
            .as_ref()
            .map(|p| p.worksheet_id.as_str()),
        Some(ws_a2.worksheet_id.as_str())
    );
}

#[tokio::test]
async fn backup_and_restore_preserves_placement_grading_json_identically() {
    let dir = TempDirGuard::new("placement_result_backup");
    let db_path = dir.path.join("degrau.db");
    let backup_path = dir.path.join("backup.db");

    let expected_detail;
    let ws_id;
    {
        let pool = init_db(&db_path).await.expect("init_db");
        let bundle = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
        let clock = Arc::new(FixedClock::new(DAY0_NOON));
        let services = CoreServices::with_seed_and_clock(
            bundle,
            Arc::new(FixedSeedSource::stepping(1705)),
            clock,
        );

        let student = services
            .create_student(&CreateStudentInput {
                name: "Helena".to_string(),
                birth_year: Some(2015),
            })
            .await
            .expect("helena");
        let ws = services
            .create_placement_worksheet(&student.id, Track::Multiplication)
            .await
            .expect("create ws");
        ws_id = ws.worksheet_id.clone();

        let key = services.get_answer_key(&ws_id).await.expect("key");
        let answers: Vec<GradeAnswerItem> = key
            .items
            .iter()
            .map(|it| GradeAnswerItem {
                position: it.position,
                given_answer: if it.position <= 8 {
                    it.expected_display.clone()
                } else if it.position == 9 {
                    "4200".to_string()
                } else {
                    String::new()
                },
            })
            .collect();
        services
            .grade_placement_worksheet(&student.id, &ws_id, &GradeSubmission::Answers { answers })
            .await
            .expect("grade placement");

        expected_detail = services
            .get_placement_result(&ws_id)
            .await
            .expect("detail before backup");
        assert!(expected_detail.details_available);

        services
            .export_backup_to(&backup_path)
            .await
            .expect("export backup");

        // Simula perda dos dados no banco atual apagando o setting
        sqlx::query("DELETE FROM setting WHERE setting_key = ?1")
            .bind(placement_grading_setting_key(&ws_id))
            .execute(&pool)
            .await
            .expect("delete setting before restore");

        let candidate = services
            .register_restore_candidate(backup_path.clone())
            .await
            .expect("register candidate");
        services
            .stage_restore_from_token(&candidate.token)
            .await
            .expect("stage restore");

        close_db_pool(&pool).await;
    }

    // Aplica restauração pendente e reabre o banco
    let outcome = apply_pending_restore(&db_path)
        .await
        .expect("apply_pending_restore");
    assert!(matches!(outcome, degrau_core::RestoreOutcome::Applied));

    let pool2 = init_db(&db_path).await.expect("reopen db");
    let bundle2 = SqliteStore::with_db_path(pool2.clone(), db_path.clone()).into_bundle();
    let services2 = CoreServices::with_seed_and_clock(
        bundle2,
        Arc::new(FixedSeedSource::stepping(1705)),
        Arc::new(FixedClock::new(DAY0_NOON)),
    );

    let restored_detail = services2
        .get_placement_result(&ws_id)
        .await
        .expect("detail after restore");
    assert_eq!(restored_detail, expected_detail);

    close_db_pool(&pool2).await;
}

#[tokio::test]
async fn student_answer_text_never_appears_in_tracing_logs_or_audit_log() {
    let capture = LogCapture::default();
    let _guard = tracing::subscriber::set_default(capture.clone());

    let (services, _clock, _pool) = make_memory_env(1706).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Sofia".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("sofia");

    let ws = services
        .create_placement_worksheet(&student.id, Track::Addition)
        .await
        .expect("create ws");
    let key = services
        .get_answer_key(&ws.worksheet_id)
        .await
        .expect("key");

    let sentinel_answer = "987654321";
    let answers: Vec<GradeAnswerItem> = key
        .items
        .iter()
        .map(|it| GradeAnswerItem {
            position: it.position,
            given_answer: if it.position == 1 {
                sentinel_answer.to_string()
            } else {
                String::new()
            },
        })
        .collect();

    services
        .grade_placement_worksheet(
            &student.id,
            &ws.worksheet_id,
            &GradeSubmission::Answers { answers },
        )
        .await
        .expect("grade placement");

    let detail = services
        .get_placement_result(&ws.worksheet_id)
        .await
        .expect("get result");
    assert_eq!(
        detail.items[0].given_answer.as_deref(),
        Some(sentinel_answer)
    );

    // 1. Nenhum evento de tracing pode conter o texto da resposta digitada
    for line in capture.snapshot() {
        assert!(
            !line.contains(sentinel_answer),
            "Resposta do aluno vazou para log de tracing: {line}"
        );
    }

    // 2. Nenhum registro de audit_log pode conter a resposta digitada
    let audits = services
        .list_recent_audit_logs(50)
        .await
        .expect("audit logs");
    let raw_audits = serde_json::to_string(&audits).expect("serialize audits");
    assert!(
        !raw_audits.contains(sentinel_answer),
        "Resposta do aluno vazou para audit_log"
    );
}
