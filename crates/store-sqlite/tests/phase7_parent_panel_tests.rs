use degrau_core::{
    Argon2PinHasher, BlockOrigin, CoreServices, CreateStudentInput, FixedClock, FixedSeedSource,
    GradeMarkItem, GradeSubmission, PinHasher, Result as CoreResult, StageId, SubmittedAnswerInput,
    Track, SETTING_PARENT_PIN_FAILURES, SETTING_PARENT_PIN_HASH, SETTING_PARENT_PIN_LOCKED_UNTIL,
    SETTING_PARENT_RECOVERY_HASH,
};
use degrau_store_sqlite::sqlx::SqlitePool;
use degrau_store_sqlite::{init_db, SqliteStore};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

// 2026-12-10T15:00:00Z (12:00 local em UTC-3)
const BASE_UNIX: i64 = 1_796_914_800;
const DAY_SECONDS: i64 = 86_400;
const TZ_SP: i32 = -180;
const TZ_UTC: i32 = 0;
const TZ_KIRI: i32 = 840;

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

/// Wrapper que delega para Argon2id com parâmetros reduzidos de teste (m=256 KiB, t=1, p=1)
/// e conta quantas vezes `verify` foi invocado (provando curto-circuito durante bloqueio).
struct CountingTestHasher {
    inner: Argon2PinHasher,
    verify_calls: AtomicUsize,
}

impl CountingTestHasher {
    fn new() -> Self {
        Self {
            inner: Argon2PinHasher::with_params(256, 1, 1),
            verify_calls: AtomicUsize::new(0),
        }
    }

    fn verify_count(&self) -> usize {
        self.verify_calls.load(Ordering::SeqCst)
    }
}

impl PinHasher for CountingTestHasher {
    fn hash(&self, secret: &str) -> CoreResult<String> {
        self.inner.hash(secret)
    }

    fn verify(&self, secret: &str, phc: &str) -> CoreResult<bool> {
        self.verify_calls.fetch_add(1, Ordering::SeqCst);
        self.inner.verify(secret, phc)
    }
}

async fn setup_test_env(
    prefix: &str,
) -> (
    TempDirGuard,
    PathBuf,
    SqlitePool,
    Arc<FixedClock>,
    Arc<CountingTestHasher>,
    CoreServices,
) {
    let dir = TempDirGuard::new(prefix);
    let db_path = dir.path().join("degrau.db");
    let pool = init_db(&db_path).await.expect("init_db");
    let clock = Arc::new(FixedClock::new(BASE_UNIX));
    let hasher = Arc::new(CountingTestHasher::new());
    let bundle = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
    let services = CoreServices::with_seed_clock_and_hasher(
        bundle,
        Arc::new(FixedSeedSource::stepping(100)),
        clock.clone(),
        hasher.clone(),
    );
    (dir, db_path, pool, clock, hasher, services)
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

#[tokio::test]
async fn pin_validation_and_duplicate_setup_rules() {
    let (_dir, _db, _pool, _clock, _hasher, services) = setup_test_env("p7_pin_val").await;

    let initial = services.get_panel_status().await.expect("status");
    assert!(!initial.pin_configured);
    assert_eq!(initial.locked_until_seconds_remaining, 0);

    // Inválidos: 3 dígitos, 7 dígitos, letras, vazio, confirmação divergente
    for (pin, confirm) in [
        ("123", "123"),
        ("1234567", "1234567"),
        ("12ab", "12ab"),
        ("", ""),
        ("1234", "4321"),
    ] {
        assert!(
            services.setup_parent_pin(pin, confirm).await.is_err(),
            "PIN ({pin}, {confirm}) deveria falhar"
        );
        // Nada gravado em setting
        assert!(services
            .get_setting(SETTING_PARENT_PIN_HASH)
            .await
            .expect("get_setting")
            .is_none());
    }

    // 4, 5 e 6 dígitos são aceitos (testamos 4 aqui, 5 e 6 via change_parent_pin)
    let created = services
        .setup_parent_pin("1234", "1234")
        .await
        .expect("setup 4 digits");
    assert_eq!(created.recovery_code.len(), 14);
    assert!(
        services
            .get_panel_status()
            .await
            .expect("status")
            .pin_configured
    );

    // Setup duplicado rejeitado
    assert!(services.setup_parent_pin("5678", "5678").await.is_err());

    let unlocked = services
        .unlock_parent_panel("1234")
        .await
        .expect("unlock 4");
    services
        .change_parent_pin(&unlocked.token, "1234", "12345")
        .await
        .expect("change to 5 digits");

    let unlocked5 = services
        .unlock_parent_panel("12345")
        .await
        .expect("unlock 5");
    services
        .change_parent_pin(&unlocked5.token, "12345", "123456")
        .await
        .expect("change to 6 digits");
    let unlocked6 = services
        .unlock_parent_panel("123456")
        .await
        .expect("unlock 6");
    assert_eq!(unlocked6.idle_timeout_seconds, 600);
}

#[tokio::test]
async fn progressive_lockout_skips_verify_persists_across_restart_and_shares_counter() {
    let (_dir, db_path, pool, clock, hasher, services) = setup_test_env("p7_lockout").await;

    let setup = services
        .setup_parent_pin("2468", "2468")
        .await
        .expect("setup");

    // 1..4 falhas: erro calmo, sem bloqueio
    for _ in 0..4 {
        let err = services
            .unlock_parent_panel("0000")
            .await
            .expect_err("wrong pin");
        assert!(err.parent_locked_seconds().is_none());
    }
    assert_eq!(hasher.verify_count(), 4);

    // 5ª falha => 60s
    let err5 = services
        .unlock_parent_panel("0000")
        .await
        .expect_err("5th fail");
    assert_eq!(err5.parent_locked_seconds(), Some(60));
    assert_eq!(hasher.verify_count(), 5);

    // Durante bloqueio: NEM PIN certo NEM código de recuperação invocam verify()!
    let locked_try = services
        .unlock_parent_panel("2468")
        .await
        .expect_err("still locked");
    assert_eq!(locked_try.parent_locked_seconds(), Some(60));
    let locked_reset = services
        .reset_parent_pin(&setup.recovery_code, "9999")
        .await
        .expect_err("reset also locked");
    assert_eq!(locked_reset.parent_locked_seconds(), Some(60));
    assert_eq!(
        hasher.verify_count(),
        5,
        "verify NÃO deve ser chamado durante bloqueio"
    );

    // Persistência após reinício (nova instância CoreServices no mesmo SQLite)
    clock.advance_seconds(20);
    let restarted_bundle = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
    let restarted_hasher = Arc::new(CountingTestHasher::new());
    let restarted = CoreServices::with_seed_clock_and_hasher(
        restarted_bundle,
        Arc::new(FixedSeedSource::stepping(200)),
        clock.clone(),
        restarted_hasher.clone(),
    );
    let status_after_restart = restarted.get_panel_status().await.expect("status");
    assert_eq!(status_after_restart.locked_until_seconds_remaining, 40);
    let locked_after_restart = restarted
        .unlock_parent_panel("2468")
        .await
        .expect_err("locked after restart");
    assert_eq!(locked_after_restart.parent_locked_seconds(), Some(40));
    assert_eq!(restarted_hasher.verify_count(), 0);

    // Avança clock além dos 40s restantes => bloqueio acaba; 6ª falha (via recovery errado!) => 300s
    clock.advance_seconds(41);
    let err6 = restarted
        .reset_parent_pin("AAAA-BBBB-CCCC", "1111")
        .await
        .expect_err("6th fail via recovery");
    assert_eq!(err6.parent_locked_seconds(), Some(300));

    // Avança 301s -> 7ª falha => 900s
    clock.advance_seconds(301);
    let err7 = restarted
        .unlock_parent_panel("9999")
        .await
        .expect_err("7th fail");
    assert_eq!(err7.parent_locked_seconds(), Some(900));

    // Avança 901s -> 8ª falha => 3600s
    clock.advance_seconds(901);
    let err8 = restarted
        .unlock_parent_panel("9999")
        .await
        .expect_err("8th fail");
    assert_eq!(err8.parent_locked_seconds(), Some(3600));

    // Avança 3601s -> 9ª falha => também 3600s (teto)
    clock.advance_seconds(3601);
    let err9 = restarted
        .unlock_parent_panel("9999")
        .await
        .expect_err("9th fail");
    assert_eq!(err9.parent_locked_seconds(), Some(3600));

    // Avança 3601s -> acerto zera falhas e bloqueio
    clock.advance_seconds(3601);
    let unlocked = restarted
        .unlock_parent_panel("2468")
        .await
        .expect("unlock after expiry");
    assert!(!unlocked.token.is_empty());
    assert_eq!(
        restarted
            .get_setting(SETTING_PARENT_PIN_FAILURES)
            .await
            .expect("get")
            .map(|s| s.setting_value),
        Some("0".to_string())
    );
    assert_eq!(
        restarted
            .get_setting(SETTING_PARENT_PIN_LOCKED_UNTIL)
            .await
            .expect("get")
            .map(|s| s.setting_value),
        Some(String::new())
    );
}

#[tokio::test]
async fn change_reset_recovery_invalidation_sessions_and_secret_hygiene() {
    let (_dir, _db, pool, clock, _hasher, services) = setup_test_env("p7_sessions").await;

    let pin1 = "1470";
    let setup = services.setup_parent_pin(pin1, pin1).await.expect("setup");
    let rec1 = setup.recovery_code.clone();

    // 1 sessão por vez: novo unlock revoga token anterior
    let s1 = services.unlock_parent_panel(pin1).await.expect("unlock 1");
    let s2 = services.unlock_parent_panel(pin1).await.expect("unlock 2");
    assert!(services
        .list_panel_students(&s1.token)
        .await
        .expect_err("old token revoked")
        .is_parent_session_expired());
    assert!(services.list_panel_students(&s2.token).await.is_ok());

    // Renovação por uso: após 500s usa token -> renova -> após +500s ainda válido -> após +601s expira
    clock.advance_seconds(500);
    assert!(services.list_panel_students(&s2.token).await.is_ok());
    clock.advance_seconds(500);
    assert!(services.list_panel_students(&s2.token).await.is_ok());
    clock.advance_seconds(601);
    assert!(services
        .list_panel_students(&s2.token)
        .await
        .expect_err("expired after 601s idle")
        .is_parent_session_expired());

    // lock_parent_panel invalida token imediatamente
    let s3 = services.unlock_parent_panel(pin1).await.expect("unlock 3");
    services.lock_parent_panel(&s3.token).await.expect("lock");
    assert!(services
        .list_panel_students(&s3.token)
        .await
        .expect_err("locked token")
        .is_parent_session_expired());

    // change_parent_pin com PIN atual errado -> erro e incrementa contador
    let s4 = services.unlock_parent_panel(pin1).await.expect("unlock 4");
    assert!(services
        .change_parent_pin(&s4.token, "0000", "2580")
        .await
        .is_err());
    assert_eq!(
        services
            .get_setting(SETTING_PARENT_PIN_FAILURES)
            .await
            .expect("get")
            .map(|s| s.setting_value),
        Some("1".to_string())
    );

    // change_parent_pin válido -> gera rec2, invalida rec1 e invalida sessão s4
    let pin2 = "2580";
    let changed = services
        .change_parent_pin(&s4.token, pin1, pin2)
        .await
        .expect("change ok");
    let rec2 = changed.recovery_code.clone();
    assert_ne!(rec1, rec2);
    assert!(services
        .list_panel_students(&s4.token)
        .await
        .expect_err("session invalidated on change")
        .is_parent_session_expired());

    // Código antigo rec1 não funciona mais em reset_parent_pin!
    assert!(services.reset_parent_pin(&rec1, "3690").await.is_err());

    // Reset válido com rec2 (mesmo sem hífens / minúsculas) -> gera rec3 + novo token
    let pin3 = "3690";
    let reset_res = services
        .reset_parent_pin(&rec2.replace('-', "").to_lowercase(), pin3)
        .await
        .expect("reset ok");
    assert_ne!(reset_res.recovery_code, rec2);
    assert!(services.list_panel_students(&reset_res.token).await.is_ok());

    // Higiene de segredos: NENHUM PIN, código de recuperação, hash PHC ou token em audit_log ou status DTO
    let pin_hash = services
        .get_setting(SETTING_PARENT_PIN_HASH)
        .await
        .expect("hash")
        .expect("some")
        .setting_value;
    let rec_hash = services
        .get_setting(SETTING_PARENT_RECOVERY_HASH)
        .await
        .expect("rec hash")
        .expect("some")
        .setting_value;
    assert!(pin_hash.starts_with("$argon2id$"));
    assert!(rec_hash.starts_with("$argon2id$"));

    let audit_rows: Vec<(String, String, Option<String>)> =
        degrau_store_sqlite::sqlx::query_as("SELECT action, entity, entity_id FROM audit_log")
            .fetch_all(&pool)
            .await
            .expect("audit_log");
    assert!(!audit_rows.is_empty());
    let secrets = [
        pin1,
        pin2,
        pin3,
        &rec1,
        &rec2,
        &reset_res.recovery_code,
        &pin_hash,
        &rec_hash,
        &reset_res.token,
    ];
    for (action, entity, entity_id) in &audit_rows {
        let combined = format!("{action} {entity} {}", entity_id.as_deref().unwrap_or(""));
        for secret in secrets {
            assert!(
                !combined.contains(secret),
                "Segredo vazou no audit_log: {action}"
            );
        }
    }

    let status_json =
        serde_json::to_string(&services.get_panel_status().await.expect("status")).expect("json");
    for secret in secrets {
        assert!(!status_json.contains(secret));
    }
}

#[tokio::test]
async fn reports_aggregation_timezones_paper_detail_archived_and_auth_guards() {
    let (_dir, _db, pool, clock, _hasher, services) = setup_test_env("p7_reports").await;

    services
        .setup_parent_pin("1234", "1234")
        .await
        .expect("pin");
    let token = services
        .unlock_parent_panel("1234")
        .await
        .expect("unlock")
        .token;

    // Cria 2 alunos: Ana (ativa com dados), Bia (ativa sem dados), Pedro (arquivado com 1 bloco)
    let ana = services
        .create_student(&CreateStudentInput {
            name: "Ana".to_string(),
            birth_year: Some(2017),
        })
        .await
        .expect("ana");
    let bia = services
        .create_student(&CreateStudentInput {
            name: "Bia".to_string(),
            birth_year: None,
        })
        .await
        .expect("bia");
    let pedro = services
        .create_student(&CreateStudentInput {
            name: "Pedro".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("pedro");

    // Todos os comandos de relatório exigem token válido
    let bad = "invalid-token";
    assert!(services
        .list_panel_students(bad)
        .await
        .expect_err("auth")
        .is_parent_session_expired());
    assert!(services
        .get_student_overview(bad, &ana.id, 30, TZ_SP)
        .await
        .expect_err("auth")
        .is_parent_session_expired());
    assert!(services
        .get_daily_activity(bad, &ana.id, 30, TZ_SP)
        .await
        .expect_err("auth")
        .is_parent_session_expired());
    assert!(services
        .get_streaks(bad, &ana.id, TZ_SP)
        .await
        .expect_err("auth")
        .is_parent_session_expired());
    assert!(services
        .get_common_errors(bad, &ana.id, 30, TZ_SP)
        .await
        .expect_err("auth")
        .is_parent_session_expired());
    assert!(services
        .get_block_history(bad, &ana.id, 50, 0, TZ_SP)
        .await
        .expect_err("auth")
        .is_parent_session_expired());
    assert!(services
        .get_block_detail(bad, "any-id")
        .await
        .expect_err("auth")
        .is_parent_session_expired());

    // Validação de range_days e tz_offset_minutes
    assert!(services
        .get_student_overview(&token, &ana.id, 15, TZ_SP)
        .await
        .is_err());
    assert!(services
        .get_daily_activity(&token, &ana.id, 7, 999)
        .await
        .is_err());

    // Dia -4, -3, -2 (sequência mais longa = 3 dias) e Dia -1 (ontem -> streak atual = 1 mesmo hoje sem bloco!)
    // Em UTC+14 (TZ_KIRI = 840), BASE_UNIX (15:00Z) já é o dia seguinte (+1 dia local)!
    clock.set(BASE_UNIX - 4 * DAY_SECONDS);
    let b1 = services
        .start_block(&ana.id, Track::Addition, TZ_SP)
        .await
        .expect("start b1");
    let ans1: Vec<SubmittedAnswerInput> = b1
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 3_000,
        })
        .collect();
    services
        .submit_block(&b1.block_id, &ans1)
        .await
        .expect("sub b1");

    // Dia -3: bloco no papel com modo marcação (✓/✗) para testar given_answer = None + short_code
    clock.set(BASE_UNIX - 3 * DAY_SECONDS);
    let sheets = services
        .create_worksheets(&ana.id, Track::Addition, None, 1)
        .await
        .expect("ws");
    let marks: Vec<GradeMarkItem> = (1..=20)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos <= 18,
            not_done: false,
        })
        .collect();
    services
        .grade_worksheet(
            &ana.id,
            &sheets[0].worksheet_id,
            &GradeSubmission::Marks { marks },
            120,
            TZ_SP,
        )
        .await
        .expect("grade ws");

    // Dia -2: bloco de tela em subtração (encerra sequência de 3 dias: -4, -3, -2)
    clock.set(BASE_UNIX - 2 * DAY_SECONDS);
    let b3 = services
        .start_block(&ana.id, Track::Subtraction, TZ_SP)
        .await
        .expect("start b3");
    let ans3: Vec<SubmittedAnswerInput> = b3
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 4_000,
        })
        .collect();
    services
        .submit_block(&b3.block_id, &ans3)
        .await
        .expect("sub b3");

    // Dia -1 (lacuna no dia -1? Não, deixemos lacuna no dia -2 para testar streak atual = 1 vs longest = 2!
    // Ops: já fizemos -4, -3, -2; agora avançamos para hoje + 1 dia sem praticar no meio, ou seja,
    // se avançarmos clock para BASE_UNIX + 2*DAY_SECONDS e fizermos bloco em BASE_UNIX + DAY_SECONDS (ontem),
    // então streak atual = 1 (ontem), longest = 3 (-4,-3,-2)!)
    clock.set(BASE_UNIX + DAY_SECONDS);
    let b4 = services
        .start_block(&ana.id, Track::Multiplication, TZ_SP)
        .await
        .expect("start b4");
    let ans4: Vec<SubmittedAnswerInput> = b4
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 5_000,
        })
        .collect();
    services
        .submit_block(&b4.block_id, &ans4)
        .await
        .expect("sub b4");

    // Pedro faz 1 bloco e depois é arquivado
    let bp = services
        .start_block(&pedro.id, Track::Division, TZ_SP)
        .await
        .expect("start pedro");
    let ansp: Vec<SubmittedAnswerInput> = bp
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 4_000,
        })
        .collect();
    services
        .submit_block(&bp.block_id, &ansp)
        .await
        .expect("sub pedro");

    // Agora o "hoje" do relatório é BASE_UNIX + 2 * DAY_SECONDS (Ana não praticou hoje, praticou ontem!)
    clock.set(BASE_UNIX + 2 * DAY_SECONDS);
    let token = services
        .unlock_parent_panel("1234")
        .await
        .expect("unlock after seeding")
        .token;
    services
        .archive_student_authorized(&pedro.id, Some(&token))
        .await
        .expect("archive pedro");

    // list_panel_students inclui ativos + arquivados
    let panel_students = services
        .list_panel_students(&token)
        .await
        .expect("students");
    assert_eq!(panel_students.len(), 3);
    let pedro_entry = panel_students
        .iter()
        .find(|s| s.id == pedro.id)
        .expect("pedro listed");
    assert!(pedro_entry.archived);

    // Aluno arquivado é consultável normalmente
    let pedro_hist = services
        .get_block_history(&token, &pedro.id, 50, 0, TZ_SP)
        .await
        .expect("pedro hist");
    assert_eq!(pedro_hist.total, 1);

    // Aluno sem dados (Bia) retorna structs vazias sem erro
    let bia_ov = services
        .get_student_overview(&token, &bia.id, 30, TZ_SP)
        .await
        .expect("bia ov");
    assert_eq!(bia_ov.tracks.len(), 9);
    assert!(bia_ov
        .tracks
        .iter()
        .all(|t| t.blocks_in_range == 0 && t.accuracy_percent.is_none()));
    let bia_daily = services
        .get_daily_activity(&token, &bia.id, 7, TZ_SP)
        .await
        .expect("bia daily");
    assert_eq!(bia_daily.len(), 7);
    assert!(bia_daily.iter().all(|d| d.blocks_count == 0));
    let bia_streaks = services
        .get_streaks(&token, &bia.id, TZ_SP)
        .await
        .expect("bia streaks");
    assert_eq!(bia_streaks.current_streak_days, 0);
    assert_eq!(bia_streaks.longest_streak_days, 0);
    let bia_err = services
        .get_common_errors(&token, &bia.id, 30, TZ_SP)
        .await
        .expect("bia err");
    assert_eq!(bia_err.total_errors, 0);
    assert!(bia_err.top_tags.is_empty());
    assert!(bia_err.top_missed_prompts.is_empty());

    // Streaks de Ana: ontem => current = 1 (mesmo hoje sem bloco), longest = 3 (-4, -3, -2)
    let ana_streaks = services
        .get_streaks(&token, &ana.id, TZ_SP)
        .await
        .expect("streaks");
    assert_eq!(ana_streaks.current_streak_days, 1);
    assert_eq!(ana_streaks.longest_streak_days, 3);

    // Atividade diária contínua (7 dias com zeros nos dias sem treino) nos 3 fusos (-180, 0, +840)
    let daily_sp = services
        .get_daily_activity(&token, &ana.id, 7, TZ_SP)
        .await
        .expect("daily sp");
    let daily_utc = services
        .get_daily_activity(&token, &ana.id, 7, TZ_UTC)
        .await
        .expect("daily utc");
    let daily_kiri = services
        .get_daily_activity(&token, &ana.id, 7, TZ_KIRI)
        .await
        .expect("daily kiri");
    assert_eq!(daily_sp.len(), 7);
    assert_eq!(daily_utc.len(), 7);
    assert_eq!(daily_kiri.len(), 7);
    assert_eq!(daily_sp.iter().map(|d| d.blocks_count).sum::<u64>(), 4);
    assert_eq!(daily_sp.iter().map(|d| d.screen_blocks).sum::<u64>(), 3);
    assert_eq!(daily_sp.iter().map(|d| d.paper_blocks).sum::<u64>(), 1);
    // Em UTC+14 o último dia local é +1 em relação a UTC-3 (15:00Z = 12:00 UTC-3 vs 05:00 dia seguinte UTC+14)
    assert!(daily_kiri.last().unwrap().local_day > daily_sp.last().unwrap().local_day);

    // Histórico paginado + short_code no bloco de papel + detalhe com given_answer = None
    let hist_p1 = services
        .get_block_history(&token, &ana.id, 2, 0, TZ_SP)
        .await
        .expect("hist p1");
    let hist_p2 = services
        .get_block_history(&token, &ana.id, 2, 2, TZ_SP)
        .await
        .expect("hist p2");
    assert_eq!(hist_p1.total, 4);
    assert_eq!(hist_p1.items.len(), 2);
    assert_eq!(hist_p2.items.len(), 2);

    let paper_item = hist_p1
        .items
        .iter()
        .chain(hist_p2.items.iter())
        .find(|b| b.origin == BlockOrigin::Paper)
        .expect("paper block in history");
    assert_eq!(paper_item.short_code.as_deref(), Some("F-0001"));

    let paper_detail = services
        .get_block_detail(&token, &paper_item.block_result_id)
        .await
        .expect("paper detail");
    assert_eq!(paper_detail.len(), 20);
    assert!(paper_detail
        .iter()
        .any(|a| !a.is_correct && a.given_answer.is_none()));

    // Insere tentativas sintéticas específicas para testar:
    // - tags separadas por vírgula ("carry,times_table_7") + fallback "other" quando error_tag IS NULL
    // - limiar total_count >= 2 para top_missed_prompts
    // - desempate: wrong_count DESC, ratio (wrong/total) DESC, prompt ASC
    let synthetic_block_id = Uuid::now_v7().to_string();
    let ts_now = "2026-12-12T15:00:00Z";
    degrau_store_sqlite::sqlx::query(
        r#"
        INSERT INTO block_result (
            id, student_id, track, stage_id, origin, seed, question_count, correct_count,
            total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at
        ) VALUES (?1, ?2, 'multiplication', 'multiplication.05', 'screen', '1', 10, 4, 100, 10, 'repeat', 1, ?3, ?3)
        "#,
    )
    .bind(&synthetic_block_id)
    .bind(&bia.id)
    .bind(ts_now)
    .execute(&pool)
    .await
    .expect("insert synthetic block");

    let synthetic_attempts: &[(&str, bool, Option<&str>)] = &[
        // "7 × 8": 2 erradas de 2 (ratio 1.0)
        ("7 × 8", false, Some("times_table_7,times_table_8")),
        ("7 × 8", false, Some("times_table_7")),
        // "6 × 7": 2 erradas de 3 (ratio 0.66) -> mesmo wrong_count=2, ratio menor que "7 × 8"
        ("6 × 7", false, Some("times_table_7")),
        ("6 × 7", false, None), // cai em "other"
        ("6 × 7", true, None),
        // "3 × 9": 2 erradas de 2 (ratio 1.0) -> empata com "7 × 8", desempate prompt ASC => "3 × 9" antes de "7 × 8"!
        ("3 × 9", false, Some("times_table_3")),
        ("3 × 9", false, Some("times_table_3")),
        // "9 × 9": 1 errada de 1 (total_count < 2 => NÃO entra em top_missed_prompts)
        ("9 × 9", false, Some("times_table_9")),
    ];

    for (idx, (prompt, ok, tag)) in synthetic_attempts.iter().enumerate() {
        degrau_store_sqlite::sqlx::query(
            r#"
            INSERT INTO attempt (
                id, block_result_id, student_id, stage_id, origin, position, prompt,
                expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at
            ) VALUES (?1, ?2, ?3, 'multiplication.05', 'screen', ?4, ?5, '1', '0', ?6, 2000, ?7, ?8, ?8)
            "#,
        )
        .bind(Uuid::now_v7().to_string())
        .bind(&synthetic_block_id)
        .bind(&bia.id)
        .bind((idx + 1) as i64)
        .bind(prompt)
        .bind(if *ok { 1_i64 } else { 0_i64 })
        .bind(*tag)
        .bind(ts_now)
        .execute(&pool)
        .await
        .expect("insert synthetic attempt");
    }

    let bia_errors = services
        .get_common_errors(&token, &bia.id, 30, TZ_SP)
        .await
        .expect("bia common errors");
    assert_eq!(bia_errors.total_errors, 7);
    // "times_table_7" aparece 3x (pos 1,2,3); "other" aparece 1x (pos 4)
    assert_eq!(bia_errors.top_tags[0].tag, "times_table_7");
    assert_eq!(bia_errors.top_tags[0].count, 3);
    assert_eq!(bia_errors.top_tags[0].percent_of_errors, (3 * 100) / 7); // floor = 42
    assert!(bia_errors
        .top_tags
        .iter()
        .any(|t| t.tag == "other" && t.count == 1));
    assert_eq!(bia_errors.top_missed_prompts.len(), 3);
    assert_eq!(bia_errors.top_missed_prompts[0].prompt, "3 × 9");
    assert_eq!(bia_errors.top_missed_prompts[1].prompt, "7 × 8");
    assert_eq!(bia_errors.top_missed_prompts[2].prompt, "6 × 7");
    assert!(!bia_errors
        .top_missed_prompts
        .iter()
        .any(|p| p.prompt == "9 × 9"));

    // Overview verifica accuracy floor e contadores
    let ana_ov = services
        .get_student_overview(&token, &ana.id, 30, TZ_SP)
        .await
        .expect("ana ov");
    let add_ov = ana_ov
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .expect("add track");
    assert_eq!(add_ov.blocks_in_range, 2);
    // 20/20 + 18/20 = 38/40 => floor(3800/40) = 95
    assert_eq!(add_ov.accuracy_percent, Some(95));
    assert_eq!(add_ov.advance_count, 2);
}

#[tokio::test]
async fn performance_5000_blocks_100000_attempts_under_500ms() {
    let (_dir, _db, pool, clock, _hasher, services) = setup_test_env("p7_perf_5k").await;

    services
        .setup_parent_pin("9876", "9876")
        .await
        .expect("pin");
    let token = services
        .unlock_parent_panel("9876")
        .await
        .expect("unlock")
        .token;

    let student = services
        .create_student(&CreateStudentInput {
            name: "Carga 5k".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("student");

    // Popula 5.000 block_results × 20 attempts = 100.000 attempts em uma única transação SQLite
    let mut tx = pool.begin().await.expect("begin bulk tx");
    let tracks = ["addition", "subtraction", "multiplication", "division"];
    let stages = [
        StageId::new(Track::Addition, 4).expect("s").to_string(),
        StageId::new(Track::Subtraction, 4).expect("s").to_string(),
        StageId::new(Track::Multiplication, 5)
            .expect("s")
            .to_string(),
        StageId::new(Track::Division, 3).expect("s").to_string(),
    ];
    let outcomes = ["advance", "repeat", "regress"];
    let tags = [
        "carry",
        "borrow",
        "times_table_7",
        "times_table_8",
        "remainder",
    ];
    let mut sample_block_id = String::new();

    // Distribui 5.000 blocos ao longo de 500 dias (10 blocos/dia -> 900 blocos na janela de 90 dias = 18.000 attempts!)
    for i in 0..5_000_usize {
        let block_id = Uuid::now_v7().to_string();
        if i == 4_999 {
            sample_block_id = block_id.clone();
        }
        let day_offset = (4_999 - i) / 10;
        let unix = BASE_UNIX - (day_offset as i64) * DAY_SECONDS + ((i % 10) as i64) * 60;
        let ts = chrono::DateTime::<chrono::Utc>::from_timestamp(unix, 0)
            .expect("ts")
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
        let t_idx = i % 4;
        let outcome = outcomes[i % 3];
        let origin = if i % 5 == 0 { "paper" } else { "screen" };

        degrau_store_sqlite::sqlx::query(
            r#"
            INSERT INTO block_result (
                id, student_id, track, stage_id, origin, seed, question_count, correct_count,
                total_seconds, avg_seconds_per_question, outcome, engine_version, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, '1', 20, 18, 160, 8, ?6, 1, ?7, ?7)
            "#,
        )
        .bind(&block_id)
        .bind(&student.id)
        .bind(tracks[t_idx])
        .bind(&stages[t_idx])
        .bind(origin)
        .bind(outcome)
        .bind(&ts)
        .execute(&mut *tx)
        .await
        .expect("insert block_result");

        for pos in 1..=20_i64 {
            let is_correct = pos <= 18;
            let prompt = format!("{} × {}", (pos % 8) + 2, ((i + pos as usize) % 8) + 2);
            let error_tag = if is_correct {
                None
            } else {
                Some(tags[(i + pos as usize) % tags.len()])
            };
            degrau_store_sqlite::sqlx::query(
                r#"
                INSERT INTO attempt (
                    id, block_result_id, student_id, stage_id, origin, position, prompt,
                    expected_answer, given_answer, is_correct, elapsed_ms, error_tag, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?10, ?5, ?6, '42', '42', ?7, 4000, ?8, ?9, ?9)
                "#,
            )
            .bind(Uuid::now_v7().to_string())
            .bind(&block_id)
            .bind(&student.id)
            .bind(&stages[t_idx])
            .bind(pos)
            .bind(&prompt)
            .bind(if is_correct { 1_i64 } else { 0_i64 })
            .bind(error_tag)
            .bind(&ts)
            .bind(origin)
            .execute(&mut *tx)
            .await
            .expect("insert attempt");
        }
    }
    tx.commit().await.expect("commit bulk tx");
    clock.set(BASE_UNIX + 300);

    let t_ov = Instant::now();
    let ov = services
        .get_student_overview(&token, &student.id, 90, TZ_SP)
        .await
        .expect("overview 5k");
    let ms_ov = t_ov.elapsed().as_millis();
    assert_eq!(ov.tracks.len(), 9);

    let t_daily = Instant::now();
    let daily = services
        .get_daily_activity(&token, &student.id, 90, TZ_SP)
        .await
        .expect("daily 5k");
    let ms_daily = t_daily.elapsed().as_millis();
    assert_eq!(daily.len(), 90);

    let t_streaks = Instant::now();
    let streaks = services
        .get_streaks(&token, &student.id, TZ_SP)
        .await
        .expect("streaks 5k");
    let ms_streaks = t_streaks.elapsed().as_millis();
    assert_eq!(streaks.longest_streak_days, 500);

    let t_errors = Instant::now();
    let errors = services
        .get_common_errors(&token, &student.id, 90, TZ_SP)
        .await
        .expect("errors 5k");
    let ms_errors = t_errors.elapsed().as_millis();
    assert!(errors.total_errors > 0);
    assert!(!errors.top_tags.is_empty());

    let t_hist = Instant::now();
    let hist = services
        .get_block_history(&token, &student.id, 50, 0, TZ_SP)
        .await
        .expect("history 5k");
    let ms_hist = t_hist.elapsed().as_millis();
    assert_eq!(hist.total, 5_000);
    assert_eq!(hist.items.len(), 50);

    let t_detail = Instant::now();
    let detail = services
        .get_block_detail(&token, &sample_block_id)
        .await
        .expect("detail 5k");
    let ms_detail = t_detail.elapsed().as_millis();
    assert_eq!(detail.len(), 20);

    eprintln!(
        "[PERF 5000 blocks / 100000 attempts] overview={}ms daily={}ms streaks={}ms common_errors={}ms history={}ms detail={}ms",
        ms_ov, ms_daily, ms_streaks, ms_errors, ms_hist, ms_detail
    );

    for (name, ms) in [
        ("get_student_overview(90)", ms_ov),
        ("get_daily_activity(90)", ms_daily),
        ("get_streaks", ms_streaks),
        ("get_common_errors(90)", ms_errors),
        ("get_block_history(50,0)", ms_hist),
        ("get_block_detail", ms_detail),
    ] {
        assert!(
            ms < 500,
            "Consulta {name} excedeu limite de 500ms com 5.000 blocos: {ms}ms"
        );
    }
}
