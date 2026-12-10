use degrau_core::{
    goal_seconds, scaled_goal_seconds, Argon2PinHasher, CoreServices, CreateStudentInput,
    FixedClock, FixedSeedSource, GradeMarkItem, GradeSubmission, Outcome, StageId,
    SubmittedAnswerInput, Track, ALLOWED_PACE_PERCENTS, SETTING_PARENT_PIN_HASH,
    SETTING_PARENT_RECOVERY_HASH,
};
use degrau_store_sqlite::sqlx::SqlitePool;
use degrau_store_sqlite::{apply_pending_restore, init_db, SqliteStore};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

// 2026-12-10T15:00:00Z (12:00 local em UTC-3)
const BASE_UNIX: i64 = 1_796_914_800;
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

async fn setup_test_env(
    prefix: &str,
) -> (
    TempDirGuard,
    PathBuf,
    SqlitePool,
    Arc<FixedClock>,
    CoreServices,
) {
    let dir = TempDirGuard::new(prefix);
    let db_path = dir.path().join("degrau.db");
    let pool = init_db(&db_path).await.expect("init_db");
    let clock = Arc::new(FixedClock::new(BASE_UNIX));
    let bundle = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
    let services = CoreServices::with_seed_clock_and_hasher(
        bundle,
        Arc::new(FixedSeedSource::stepping(100)),
        clock.clone(),
        Arc::new(Argon2PinHasher::with_params(256, 1, 1)),
    );
    (dir, db_path, pool, clock, services)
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

/// Implementação independente de referência para `ceil(base * pace / 100)` em inteiros.
fn reference_scaled_goal(base: u32, pace_percent: u32) -> u32 {
    let product = u64::from(base) * u64::from(pace_percent);
    let q = product / 100;
    let r = product % 100;
    u32::try_from(if r == 0 { q } else { q + 1 }).expect("u32")
}

#[tokio::test]
async fn destructive_actions_require_pin_when_configured_and_stay_free_without_pin() {
    let (dir, _db_path, _pool, clock, services) = setup_test_env("p8_pin_guard").await;

    // 1. Sem PIN configurado: archive_student, pick/register e restore funcionam sem token.
    let s_free = services
        .create_student(&CreateStudentInput {
            name: "Livre".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create");
    services
        .archive_student_authorized(&s_free.id, None)
        .await
        .expect("archive sem PIN");

    let backup_file = dir.path().join("backup-free.db");
    services
        .export_backup_to(&backup_file)
        .await
        .expect("export free");
    let cand_free = services
        .register_restore_candidate_authorized(backup_file.clone(), None)
        .await
        .expect("register sem PIN");
    services
        .stage_restore_from_token_authorized(&cand_free.token, None)
        .await
        .expect("stage sem PIN");

    // 2. Configura PIN e cria aluno para testes protegidos.
    services
        .setup_parent_pin("2468", "2468")
        .await
        .expect("setup pin");
    let s_prot = services
        .create_student(&CreateStudentInput {
            name: "Protegido".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create protegido sem token continua livre");
    services
        .set_current_student(&s_prot.id)
        .await
        .expect("trocar aluno sem token continua livre");

    // Treino e export_backup continuam livres mesmo com PIN configurado!
    let started = services
        .start_block(&s_prot.id, Track::Addition, TZ_SP)
        .await
        .expect("start_block livre");
    let answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 2_000,
        })
        .collect();
    services
        .submit_block(&started.block_id, &answers)
        .await
        .expect("submit_block livre");
    let backup_pin = dir.path().join("backup-with-pin.db");
    services
        .export_backup_to(&backup_pin)
        .await
        .expect("export_backup livre");

    // Gera sessão antiga (será revogada por nova sessão) e sessão expirada.
    let session_old = services.unlock_parent_panel("2468").await.expect("old");
    let session_to_expire = services
        .unlock_parent_panel("2468")
        .await
        .expect("to expire");
    // Revogação de sessão antiga comprovada
    let err_revoked_arch = services
        .archive_student_authorized(&s_prot.id, Some(&session_old.token))
        .await
        .expect_err("old session must fail");
    assert!(err_revoked_arch.is_parent_session_expired());

    // Avança 601s -> session_to_expire expira
    clock.advance_seconds(601);

    // 2a. archive_student: sem token => required; expirado => expired; outra sessão => expired; válido => ok
    assert!(services
        .archive_student_authorized(&s_prot.id, None)
        .await
        .expect_err("no token")
        .is_parent_session_required());
    assert!(services
        .archive_student_authorized(&s_prot.id, Some(""))
        .await
        .expect_err("empty token")
        .is_parent_session_required());
    assert!(services
        .archive_student_authorized(&s_prot.id, Some(&session_to_expire.token))
        .await
        .expect_err("expired token")
        .is_parent_session_expired());

    let valid = services.unlock_parent_panel("2468").await.expect("valid");
    services
        .archive_student_authorized(&s_prot.id, Some(&valid.token))
        .await
        .expect("archive com token válido");

    // 2b. pick/register_restore_candidate: sem token => required; expirado/revogado => expired; válido => ok
    assert!(services
        .register_restore_candidate_authorized(backup_pin.clone(), None)
        .await
        .expect_err("pick no token")
        .is_parent_session_required());
    assert!(services
        .register_restore_candidate_authorized(backup_pin.clone(), Some(&session_to_expire.token))
        .await
        .expect_err("pick expired")
        .is_parent_session_expired());
    assert!(services
        .register_restore_candidate_authorized(backup_pin.clone(), Some(&session_old.token))
        .await
        .expect_err("pick revoked")
        .is_parent_session_expired());

    let cand = services
        .register_restore_candidate_authorized(backup_pin.clone(), Some(&valid.token))
        .await
        .expect("pick com token válido");

    // 2c. restore_backup / stage_restore_from_token: sem token => required; expirado/revogado => expired; válido => ok
    assert!(services
        .stage_restore_from_token_authorized(&cand.token, None)
        .await
        .expect_err("restore no token")
        .is_parent_session_required());
    assert!(services
        .stage_restore_from_token_authorized(&cand.token, Some(&session_to_expire.token))
        .await
        .expect_err("restore expired")
        .is_parent_session_expired());
    assert!(services
        .stage_restore_from_token_authorized(&cand.token, Some(&session_old.token))
        .await
        .expect_err("restore revoked")
        .is_parent_session_expired());

    // O token candidato NÃO foi consumido pelas tentativas bloqueadas e funciona agora!
    let staged = services
        .stage_restore_from_token_authorized(&cand.token, Some(&valid.token))
        .await
        .expect("restore com token válido");
    assert!(staged.staged);
}

#[test]
fn scaled_goal_seconds_exhaustive_table_matches_independent_reference() {
    let all_stages = StageId::all();
    assert_eq!(all_stages.len(), 97);

    for stage in &all_stages {
        for tightened in [false, true] {
            let base = goal_seconds(stage, tightened).expect("base goal");
            for pace in ALLOWED_PACE_PERCENTS {
                let got = scaled_goal_seconds(stage, tightened, pace).expect("scaled");
                let expected = reference_scaled_goal(base, pace);
                assert_eq!(
                    got, expected,
                    "Divergência em {stage} (tightened={tightened}, pace={pace}%)"
                );
            }
        }
    }

    // Validação explícita de todos os exemplos da especificação:
    // base 12 (addition.01 normal): 12, 15, 18, 24
    let s12 = StageId::new(Track::Addition, 1).expect("s");
    assert_eq!(
        ALLOWED_PACE_PERCENTS.map(|p| scaled_goal_seconds(&s12, false, p).expect("ok")),
        [12, 15, 18, 24]
    );
    // apertada 10 (addition.01 tightened): 10, 13, 15, 20
    assert_eq!(
        ALLOWED_PACE_PERCENTS.map(|p| scaled_goal_seconds(&s12, true, p).expect("ok")),
        [10, 13, 15, 20]
    );

    // base 20 (addition.05 normal): 20, 25, 30, 40
    let s20 = StageId::new(Track::Addition, 5).expect("s");
    assert_eq!(
        ALLOWED_PACE_PERCENTS.map(|p| scaled_goal_seconds(&s20, false, p).expect("ok")),
        [20, 25, 30, 40]
    );
    // apertada 16 (addition.05 tightened): 16, 20, 24, 32
    assert_eq!(
        ALLOWED_PACE_PERCENTS.map(|p| scaled_goal_seconds(&s20, true, p).expect("ok")),
        [16, 20, 24, 32]
    );

    // base 35 (addition.09 normal): 35, 44, 53, 70
    let s35 = StageId::new(Track::Addition, 9).expect("s");
    assert_eq!(
        ALLOWED_PACE_PERCENTS.map(|p| scaled_goal_seconds(&s35, false, p).expect("ok")),
        [35, 44, 53, 70]
    );
    // apertada 28 (addition.09 tightened): 28, 35, 42, 56
    assert_eq!(
        ALLOWED_PACE_PERCENTS.map(|p| scaled_goal_seconds(&s35, true, p).expect("ok")),
        [28, 35, 42, 56]
    );

    // Valores inválidos rejeitados
    for invalid in [0_u32, 50, 99, 101, 110, 175, 250, 300] {
        assert!(
            scaled_goal_seconds(&s12, false, invalid).is_err(),
            "pace {invalid} deveria falhar"
        );
    }
}

#[tokio::test]
async fn student_pace_screen_and_paper_thresholds_independence_persistence_auth_and_backup_roundtrip(
) {
    let (dir, db_path, pool, clock, services) = setup_test_env("p8_pace").await;

    services
        .setup_parent_pin("1234", "1234")
        .await
        .expect("pin");
    let token = services
        .unlock_parent_panel("1234")
        .await
        .expect("unlock")
        .token;

    let ana = services
        .create_student(&CreateStudentInput {
            name: "Ana".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("ana");
    let bia = services
        .create_student(&CreateStudentInput {
            name: "Bia".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("bia");

    // Token obrigatório em get/set
    assert!(services
        .get_student_pace("invalido", &ana.id)
        .await
        .expect_err("auth")
        .is_parent_session_expired());
    assert!(services
        .set_student_pace("invalido", &ana.id, 150)
        .await
        .expect_err("auth")
        .is_parent_session_expired());

    // Padrão é 100%; valores inválidos são rejeitados sem gravar
    assert_eq!(
        services
            .get_student_pace(&token, &ana.id)
            .await
            .expect("get"),
        100
    );
    for invalid in [0_u32, 80, 110, 175, 250] {
        assert!(services
            .set_student_pace(&token, &ana.id, invalid)
            .await
            .is_err());
    }
    assert_eq!(
        services
            .get_student_pace(&token, &ana.id)
            .await
            .expect("still 100"),
        100
    );

    // Ajusta Ana para 150%; Bia continua independente em 100%
    assert_eq!(
        services
            .set_student_pace(&token, &ana.id, 150)
            .await
            .expect("set 150"),
        150
    );
    assert_eq!(
        services
            .get_student_pace(&token, &ana.id)
            .await
            .expect("ana 150"),
        150
    );
    assert_eq!(
        services
            .get_student_pace(&token, &bia.id)
            .await
            .expect("bia 100"),
        100
    );

    // 1. Modo Tela com ritmo 150% em addition.01 (base 12s -> efetiva 18s -> limite 360s):
    // 361s com 100% acerto => Repeat (goal_seconds == 18)
    let b_slow = services
        .start_block(&ana.id, Track::Addition, TZ_SP)
        .await
        .expect("start slow");
    let ans_slow: Vec<SubmittedAnswerInput> = b_slow
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: if i == 0 { 19_000 } else { 18_000 }, // soma = 361_000 ms => 361 s
        })
        .collect();
    let res_slow = services
        .submit_block(&b_slow.block_id, &ans_slow)
        .await
        .expect("submit slow");
    assert_eq!(res_slow.evaluation.goal_seconds, 18);
    assert_eq!(res_slow.evaluation.outcome, Outcome::Repeat);

    // 360s exatos com 18/20 (90%) => Advance (goal_seconds == 18)
    let b_exact = services
        .start_block(&ana.id, Track::Addition, TZ_SP)
        .await
        .expect("start exact");
    let ans_exact: Vec<SubmittedAnswerInput> = b_exact
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| SubmittedAnswerInput {
            position: q.position,
            given_answer: if i < 18 {
                solve_prompt(&q.prompt)
            } else {
                "999999".to_string()
            },
            elapsed_ms: 18_000, // soma = 360_000 ms => 360 s
        })
        .collect();
    let res_exact = services
        .submit_block(&b_exact.block_id, &ans_exact)
        .await
        .expect("submit exact");
    assert_eq!(res_exact.evaluation.goal_seconds, 18);
    assert_eq!(res_exact.evaluation.outcome, Outcome::Advance);

    // Bia em 100% com 250s (> 240s) repete, comprovando independência por aluno
    let b_bia = services
        .start_block(&bia.id, Track::Addition, TZ_SP)
        .await
        .expect("start bia");
    let ans_bia: Vec<SubmittedAnswerInput> = b_bia
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 12_500, // 250s > 240s
        })
        .collect();
    let res_bia = services
        .submit_block(&b_bia.block_id, &ans_bia)
        .await
        .expect("submit bia");
    assert_eq!(res_bia.evaluation.goal_seconds, 12);
    assert_eq!(res_bia.evaluation.outcome, Outcome::Repeat);

    // 2. Modo Papel com ritmo 150% em subtraction.01 (base 12s -> efetiva 18s -> limite 360s):
    let sheets = services
        .create_worksheets(&ana.id, Track::Subtraction, None, 2)
        .await
        .expect("create 2 ws");
    let marks_all_ok: Vec<GradeMarkItem> = (1..=20)
        .map(|p| GradeMarkItem {
            position: p,
            correct: true,
            not_done: false,
        })
        .collect();
    // 361s => Repeat (goal_seconds == 18)
    let graded_slow = services
        .grade_worksheet(
            &ana.id,
            &sheets[0].worksheet_id,
            &GradeSubmission::Marks {
                marks: marks_all_ok.clone(),
            },
            361,
            TZ_SP,
        )
        .await
        .expect("grade slow");
    assert_eq!(graded_slow.evaluation.goal_seconds, 18);
    assert_eq!(graded_slow.evaluation.outcome, Outcome::Repeat);

    // 360s exatos com 18/20 => Advance (goal_seconds == 18)
    let marks_18: Vec<GradeMarkItem> = (1..=20)
        .map(|p| GradeMarkItem {
            position: p,
            correct: p <= 18,
            not_done: false,
        })
        .collect();
    let graded_exact = services
        .grade_worksheet(
            &ana.id,
            &sheets[1].worksheet_id,
            &GradeSubmission::Marks { marks: marks_18 },
            360,
            TZ_SP,
        )
        .await
        .expect("grade exact");
    assert_eq!(graded_exact.evaluation.goal_seconds, 18);
    assert_eq!(graded_exact.evaluation.outcome, Outcome::Advance);

    // 3. Exporta backup contendo ritmo 150% da Ana, depois altera para 200%, reabre e restaura backup -> volta a 150%!
    let backup_path = dir.path().join("pace-backup.db");
    services
        .export_backup_to(&backup_path)
        .await
        .expect("export");
    services
        .set_student_pace(&token, &ana.id, 200)
        .await
        .expect("set 200");

    // Reabrir banco (nova conexão/serviço) confirma persistência de 200%
    pool.close().await;
    let pool2 = init_db(&db_path).await.expect("reopen 1");
    let svc2 = CoreServices::with_seed_clock_and_hasher(
        SqliteStore::with_db_path(pool2.clone(), db_path.clone()).into_bundle(),
        Arc::new(FixedSeedSource::stepping(200)),
        clock.clone(),
        Arc::new(Argon2PinHasher::with_params(256, 1, 1)),
    );
    let token2 = svc2
        .unlock_parent_panel("1234")
        .await
        .expect("unlock 2")
        .token;
    assert_eq!(
        svc2.get_student_pace(&token2, &ana.id)
            .await
            .expect("persisted 200"),
        200
    );

    // Restaura o backup onde Ana tinha 150%
    let cand = svc2
        .register_restore_candidate_authorized(backup_path, Some(&token2))
        .await
        .expect("pick");
    svc2.stage_restore_from_token_authorized(&cand.token, Some(&token2))
        .await
        .expect("stage");
    pool2.close().await;

    apply_pending_restore(&db_path)
        .await
        .expect("apply restore");
    let pool3 = init_db(&db_path).await.expect("reopen 2");
    let svc3 = CoreServices::with_seed_clock_and_hasher(
        SqliteStore::with_db_path(pool3.clone(), db_path.clone()).into_bundle(),
        Arc::new(FixedSeedSource::stepping(300)),
        clock.clone(),
        Arc::new(Argon2PinHasher::with_params(256, 1, 1)),
    );
    let token3 = svc3
        .unlock_parent_panel("1234")
        .await
        .expect("unlock 3")
        .token;
    assert_eq!(
        svc3.get_student_pace(&token3, &ana.id)
            .await
            .expect("restored 150"),
        150
    );
}

#[tokio::test]
async fn support_info_contains_only_aggregate_diagnostics_and_never_leaks_pii_or_secrets() {
    let (dir, _db_path, _pool, _clock, services) = setup_test_env("p8_support").await;

    let pin = "4829";
    let setup = services.setup_parent_pin(pin, pin).await.expect("pin");
    let unlocked = services.unlock_parent_panel(pin).await.expect("unlock");

    let sentinel_name_1 = "ZEBRA_SENTINELA_9918";
    let sentinel_name_2 = "ORION_SENTINELA_7723";
    let s1 = services
        .create_student(&CreateStudentInput {
            name: sentinel_name_1.to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("s1");
    let _s2 = services
        .create_student(&CreateStudentInput {
            name: sentinel_name_2.to_string(),
            birth_year: Some(2017),
        })
        .await
        .expect("s2");

    // 1 bloco na tela com resposta sentinela única
    let started = services
        .start_block(&s1.id, Track::Addition, TZ_SP)
        .await
        .expect("start");
    let sentinel_answer = "888777";
    let first_prompt = started.questions[0].prompt.clone();
    let answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| SubmittedAnswerInput {
            position: q.position,
            given_answer: if i == 0 {
                sentinel_answer.to_string()
            } else {
                solve_prompt(&q.prompt)
            },
            elapsed_ms: 2_000,
        })
        .collect();
    services
        .submit_block(&started.block_id, &answers)
        .await
        .expect("submit");

    // 2 folhas: 1 corrigida + 1 pendente
    let sheets = services
        .create_worksheets(&s1.id, Track::Subtraction, None, 2)
        .await
        .expect("ws");
    let marks: Vec<GradeMarkItem> = (1..=20)
        .map(|p| GradeMarkItem {
            position: p,
            correct: true,
            not_done: false,
        })
        .collect();
    services
        .grade_worksheet(
            &s1.id,
            &sheets[0].worksheet_id,
            &GradeSubmission::Marks { marks },
            120,
            TZ_SP,
        )
        .await
        .expect("grade");

    // Exporta backup para popular last_backup_at
    let backup_dest = dir.path().join("support-test-backup.db");
    services
        .export_backup_to(&backup_dest)
        .await
        .expect("backup");

    let log_dir = dir.path().join("logs");
    let info = services
        .get_support_info(
            "0.9.0",
            "Windows (x86_64)",
            Some("131.0.2903.112"),
            &log_dir,
        )
        .await
        .expect("get_support_info");

    assert_eq!(info.app_version, "0.9.0");
    assert_eq!(
        info.schema_version,
        degrau_store_sqlite::CURRENT_MAX_MIGRATION
    );
    assert_eq!(info.os_info, "Windows (x86_64)");
    assert_eq!(info.webview_version.as_deref(), Some("131.0.2903.112"));
    assert_eq!(info.active_students_count, 2);
    assert_eq!(info.blocks_count, 2);
    assert_eq!(info.pending_worksheets_count, 1);
    assert_eq!(info.graded_worksheets_count, 1);
    assert!(info.last_backup_at.is_some());
    assert!(info.formatted_text.contains("Versão do app: 0.9.0"));
    assert!(info
        .formatted_text
        .contains("Folhas pendentes/corrigidas: 1/1"));

    let pin_hash = services
        .get_setting(SETTING_PARENT_PIN_HASH)
        .await
        .expect("get")
        .expect("some")
        .setting_value;
    let rec_hash = services
        .get_setting(SETTING_PARENT_RECOVERY_HASH)
        .await
        .expect("get")
        .expect("some")
        .setting_value;

    let serialized = serde_json::to_string(&info).expect("serialize");
    for forbidden in [
        sentinel_name_1,
        sentinel_name_2,
        sentinel_answer,
        &first_prompt,
        pin,
        &setup.recovery_code,
        &unlocked.token,
        &pin_hash,
        &rec_hash,
    ] {
        assert!(
            !info.formatted_text.contains(forbidden),
            "formatted_text vazou dado sensível: {forbidden}"
        );
        assert!(
            !serialized.contains(forbidden),
            "DTO SupportInfo vazou dado sensível: {forbidden}"
        );
    }
}
