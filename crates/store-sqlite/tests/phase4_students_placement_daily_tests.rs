use degrau_core::{
    local_day_from_unix, BlockOrigin, BlockResultRecord, CoreError, CoreServices,
    CreateStudentInput, FixedClock, FixedSeedSource, Outcome, PlacementStep, StageId,
    StudentProgressRecord, SubmittedAnswerInput, Track, ENGINE_VERSION, MAX_PENDING_PLACEMENTS,
};
use degrau_store_sqlite::{init_memory_db, SqliteStore};
use std::sync::Arc;
use uuid::Uuid;

const TZ_BRT: i32 = -180; // UTC-3
const BASE_UNIX: i64 = 1_796_300_000; // 2026-12-03T12:13:20Z

fn solve_prompt(prompt: &str) -> String {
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

async fn make_services_with_clock(seed: u64, initial_unix: i64) -> (CoreServices, Arc<FixedClock>) {
    let pool = init_memory_db().await.expect("init_memory_db");
    let bundle = SqliteStore::new(pool).into_bundle();
    let clock = Arc::new(FixedClock::new(initial_unix));
    let services = CoreServices::with_seed_and_clock(
        bundle,
        Arc::new(FixedSeedSource::stepping(seed)),
        clock.clone(),
    );
    (services, clock)
}

async fn complete_perfect_block(
    services: &CoreServices,
    student_id: &str,
    track: Track,
    tz_offset_minutes: i32,
) {
    let started = services
        .start_block(student_id, track, tz_offset_minutes)
        .await
        .expect("start_block");
    let answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 3_000,
        })
        .collect();
    services
        .submit_block(&started.block_id, &answers)
        .await
        .expect("submit_block");
}

#[tokio::test]
async fn students_validation_case_insensitive_uniqueness_archive_and_current_student() {
    let (services, _clock) = make_services_with_clock(10, BASE_UNIX).await;

    // Validações de nome: vazio, só espaços, >40 chars, controle
    assert!(matches!(
        services
            .create_student(&CreateStudentInput {
                name: "   ".to_string(),
                birth_year: None,
            })
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .create_student(&CreateStudentInput {
                name: "a".repeat(41),
                birth_year: None,
            })
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .create_student(&CreateStudentInput {
                name: "Lucas\nSilva".to_string(),
                birth_year: None,
            })
            .await,
        Err(CoreError::Validation(_))
    ));

    // Validações de birth_year: <2000 e >2100 rejeitados; 2000 e 2100 aceitos
    assert!(matches!(
        services
            .create_student(&CreateStudentInput {
                name: "Pedro".to_string(),
                birth_year: Some(1999),
            })
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .create_student(&CreateStudentInput {
                name: "Pedro".to_string(),
                birth_year: Some(2101),
            })
            .await,
        Err(CoreError::Validation(_))
    ));

    // Criação válida com trim e 40 chars exatos
    let name_40 = "Á".repeat(40);
    let s1 = services
        .create_student(&CreateStudentInput {
            name: format!("  {name_40}  "),
            birth_year: Some(2000),
        })
        .await
        .expect("create s1");
    assert_eq!(s1.name, name_40);
    assert_eq!(s1.birth_year, Some(2000));

    // Duplicado sem diferenciar caixa (inclusive Unicode) => Conflict
    assert!(matches!(
        services
            .create_student(&CreateStudentInput {
                name: "á".repeat(40),
                birth_year: None,
            })
            .await,
        Err(CoreError::Conflict(_))
    ));

    let s2 = services
        .create_student(&CreateStudentInput {
            name: "Lucas".to_string(),
            birth_year: Some(2100),
        })
        .await
        .expect("create s2");
    assert!(matches!(
        services
            .create_student(&CreateStudentInput {
                name: "lUcAs".to_string(),
                birth_year: None,
            })
            .await,
        Err(CoreError::Conflict(_))
    ));

    // Update: impede colisão com outro aluno, mas permite alterar a própria caixa/nome e birth_year
    assert!(matches!(
        services.update_student(&s2.id, &name_40, Some(2015)).await,
        Err(CoreError::Conflict(_))
    ));
    let updated_s2 = services
        .update_student(&s2.id, "  LUCAS  ", Some(2016))
        .await
        .expect("update own name case");
    assert_eq!(updated_s2.name, "LUCAS");
    assert_eq!(updated_s2.birth_year, Some(2016));

    // get_current_student / set_current_student
    assert!(services
        .get_current_student()
        .await
        .expect("no current")
        .is_none());
    services
        .set_current_student(&s2.id)
        .await
        .expect("set current");
    assert_eq!(
        services
            .get_current_student()
            .await
            .expect("get current")
            .expect("some")
            .id,
        s2.id
    );

    // Completa um bloco antes de arquivar para provar que o progresso permanece preservado no banco
    complete_perfect_block(&services, &s2.id, Track::Addition, TZ_BRT).await;

    // Arquivar limpa current_student_id, oculta da lista e preserva progresso/blocos no SQLite
    services
        .archive_student(&s2.id)
        .await
        .expect("archive_student");
    assert!(services
        .get_current_student()
        .await
        .expect("get current after archive")
        .is_none());
    assert!(services
        .stores
        .settings
        .get("current_student_id")
        .await
        .expect("setting cleared")
        .is_none());

    let listed = services.list_students().await.expect("list active");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, s1.id);

    // Progresso e blocos preservados no banco após soft-delete
    assert!(services
        .stores
        .progress
        .get_by_student_and_track(&s2.id, Track::Addition)
        .await
        .expect("preserved progress")
        .is_some());
    assert_eq!(
        services
            .stores
            .blocks
            .list_all_by_student(&s2.id)
            .await
            .expect("preserved blocks")
            .len(),
        1
    );

    // Se setting apontar para aluno inexistente, get_current_student limpa a chave e retorna None
    services
        .set_setting("current_student_id", &Uuid::now_v7().to_string())
        .await
        .expect("force stale setting");
    assert!(services
        .get_current_student()
        .await
        .expect("stale cleared")
        .is_none());
    assert!(services
        .stores
        .settings
        .get("current_student_id")
        .await
        .expect("setting deleted")
        .is_none());
}

#[tokio::test]
async fn placement_scenarios_persistence_overwrite_validation_dto_safety_and_abort() {
    let (services, _clock) = make_services_with_clock(100, BASE_UNIX).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Marina".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create student");

    // 1) Perfeito até etapa 3 (15 acertos) + 2 erros seguidos na etapa 4 => placed 02, last_mastered 03
    let mut step = services
        .start_placement(&student.id, Track::Addition)
        .await
        .expect("start placement");

    // Verifica que DTO em andamento nunca vaza resposta, etapa nem tags
    let raw_start = serde_json::to_string(&step).expect("serialize placement step");
    assert!(!raw_start.contains("\"answer\""));
    assert!(!raw_start.contains("stage_id"));
    assert!(!raw_start.contains("error_tags"));

    let mut last_placement_id = String::new();
    for i in 0..17 {
        let PlacementStep::InProgress {
            placement_id,
            question,
            question_number,
        } = step
        else {
            panic!("esperava InProgress na questão {}", i + 1);
        };
        assert_eq!(question_number, (i + 1) as u32);
        last_placement_id = placement_id.clone();

        let answer = if i < 15 {
            solve_prompt(&question.prompt)
        } else {
            "999999".to_string()
        };
        step = services
            .placement_answer(&placement_id, &answer)
            .await
            .expect("placement_answer");
    }

    let PlacementStep::Finished { result } = step else {
        panic!("esperava Finished após 17 respostas");
    };
    assert_eq!(result.track, Track::Addition);
    assert_eq!(
        result.placed_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    assert_eq!(
        result.last_mastered,
        Some(StageId::new(Track::Addition, 3).expect("add.03"))
    );
    assert_eq!(result.questions_asked, 17);

    // Verifica persistência: placed_by_placement = true, counters zerados e ZERO block_result/attempt
    let stored = services
        .stores
        .progress
        .get_by_student_and_track(&student.id, Track::Addition)
        .await
        .expect("get progress")
        .expect("progress exists");
    assert_eq!(
        stored.current_stage_id,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    assert!(stored.placed_by_placement);
    assert_eq!(stored.consecutive_approvals, 0);
    assert!(!stored.time_goal_tightened);
    assert!(services
        .stores
        .blocks
        .list_all_by_student(&student.id)
        .await
        .expect("no blocks")
        .is_empty());

    // Responder após fim => CoreError::Validation sem gravar nada
    assert!(matches!(
        services.placement_answer(&last_placement_id, "4").await,
        Err(CoreError::Validation(_))
    ));
    // placement_id desconhecido => CoreError::Validation
    assert!(matches!(
        services
            .placement_answer(&Uuid::now_v7().to_string(), "4")
            .await,
        Err(CoreError::Validation(_))
    ));

    // 2) Sobrescrita de progresso anterior: falha logo na 01 (vazia + pulada) => placed 01 sobrescreve 02
    let step2 = services
        .start_placement(&student.id, Track::Addition)
        .await
        .expect("start placement 2");
    let PlacementStep::InProgress { placement_id, .. } = step2 else {
        panic!("esperava InProgress");
    };
    let step2b = services
        .placement_answer(&placement_id, "")
        .await
        .expect("empty answer 1");
    let PlacementStep::InProgress { placement_id, .. } = step2b else {
        panic!("esperava InProgress após 1 erro");
    };
    let step2_end = services
        .placement_answer(&placement_id, "   ")
        .await
        .expect("empty answer 2");
    let PlacementStep::Finished { result: res2 } = step2_end else {
        panic!("esperava Finished após 2 erros na 01");
    };
    assert_eq!(
        res2.placed_stage,
        StageId::new(Track::Addition, 1).expect("add.01")
    );
    assert_eq!(res2.last_mastered, None);

    let overwritten = services
        .stores
        .progress
        .get_by_student_and_track(&student.id, Track::Addition)
        .await
        .expect("overwritten")
        .expect("exists");
    assert_eq!(
        overwritten.current_stage_id,
        StageId::new(Track::Addition, 1).expect("add.01")
    );
    assert!(overwritten.placed_by_placement);

    // 3) Teto de 15 questões na mesma etapa (alterna certo/errado => nunca chega a 5 certas nem 2 erradas)
    let mut cap_step = services
        .start_placement(&student.id, Track::Subtraction)
        .await
        .expect("start sub placement");
    for i in 0..15 {
        let PlacementStep::InProgress {
            placement_id,
            question,
            ..
        } = cap_step
        else {
            panic!("esperava InProgress na questão {}", i + 1);
        };
        let ans = if i % 2 == 0 {
            solve_prompt(&question.prompt)
        } else {
            "999999".to_string()
        };
        cap_step = services
            .placement_answer(&placement_id, &ans)
            .await
            .expect("cap answer");
    }
    let PlacementStep::Finished { result: cap_res } = cap_step else {
        panic!("esperava Finished no teto de 15 questões");
    };
    assert_eq!(cap_res.questions_asked, 15);
    assert_eq!(
        cap_res.placed_stage,
        StageId::new(Track::Subtraction, 1).expect("sub.01")
    );

    // 4) Dominar todas as 5 etapas da divisão (25 acertos) => last_mastered = div.05, placed = div.04
    let mut div_step = services
        .start_placement(&student.id, Track::Division)
        .await
        .expect("start div placement");
    for i in 0..25 {
        let PlacementStep::InProgress {
            placement_id,
            question,
            ..
        } = div_step
        else {
            panic!("esperava InProgress em div questão {}", i + 1);
        };
        let ans = solve_prompt(&question.prompt);
        div_step = services
            .placement_answer(&placement_id, &ans)
            .await
            .expect("div answer");
    }
    let PlacementStep::Finished { result: div_res } = div_step else {
        panic!("esperava Finished após dominar todas as 5 etapas");
    };
    assert_eq!(
        div_res.last_mastered,
        Some(StageId::new(Track::Division, 5).expect("div.05"))
    );
    assert_eq!(
        div_res.placed_stage,
        StageId::new(Track::Division, 4).expect("div.04")
    );
    assert_eq!(div_res.questions_asked, 25);

    // 5) Abort descarta sem gravar progresso; responder depois retorna Validation
    let abort_step = services
        .start_placement(&student.id, Track::Multiplication)
        .await
        .expect("start mul placement");
    let PlacementStep::InProgress { placement_id, .. } = abort_step else {
        panic!("esperava InProgress");
    };
    services.abort_placement(&placement_id).await_or_sync_ok();
    assert!(matches!(
        services.placement_answer(&placement_id, "4").await,
        Err(CoreError::Validation(_))
    ));
    assert!(services
        .stores
        .progress
        .get_by_student_and_track(&student.id, Track::Multiplication)
        .await
        .expect("mul prog")
        .is_none());

    // 6) Máx. 8 pendentes em memória descarta o mais antigo; aluno inexistente => Validation
    let mut ids = Vec::new();
    for _ in 0..=MAX_PENDING_PLACEMENTS {
        let s = services
            .start_placement(&student.id, Track::Multiplication)
            .await
            .expect("start pending");
        let PlacementStep::InProgress { placement_id, .. } = s else {
            panic!("esperava InProgress");
        };
        ids.push(placement_id);
    }
    assert!(matches!(
        services.placement_answer(&ids[0], "4").await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .start_placement(&Uuid::now_v7().to_string(), Track::Addition)
            .await,
        Err(CoreError::Validation(_))
    ));
}

trait SyncResultExt {
    fn await_or_sync_ok(self);
}
impl SyncResultExt for degrau_core::Result<()> {
    fn await_or_sync_ok(self) {
        self.expect("expected Ok(())");
    }
}

#[test]
fn local_day_offsets_boundaries_and_sign_validation() {
    // 2026-12-03T02:59:59Z em UTC-3 (-180) ainda é 2026-12-02 23:59:59 local
    // 2026-12-03T03:00:00Z em UTC-3 (-180) vira 2026-12-03 00:00:00 local
    let utc_2026_12_03_00_00: i64 = 1_796_256_000; // múltiplo exato de 86400
    assert_eq!(utc_2026_12_03_00_00 % 86_400, 0);
    let base_day = utc_2026_12_03_00_00 / 86_400;

    // Offset 0 (UTC)
    assert_eq!(
        local_day_from_unix(utc_2026_12_03_00_00 - 1, 0).expect("utc -1s"),
        base_day - 1
    );
    assert_eq!(
        local_day_from_unix(utc_2026_12_03_00_00, 0).expect("utc 0s"),
        base_day
    );

    // Offset -180 (UTC-3): virada às 03:00:00Z
    assert_eq!(
        local_day_from_unix(utc_2026_12_03_00_00 + 3 * 3600 - 1, -180).expect("brt 23:59:59"),
        base_day - 1
    );
    assert_eq!(
        local_day_from_unix(utc_2026_12_03_00_00 + 3 * 3600, -180).expect("brt 00:00:00"),
        base_day
    );

    // Offset +840 (UTC+14): virada às 10:00:00Z do dia anterior (14h antes)
    assert_eq!(
        local_day_from_unix(utc_2026_12_03_00_00 + 10 * 3600 - 1, 840).expect("+14 23:59:59"),
        base_day
    );
    assert_eq!(
        local_day_from_unix(utc_2026_12_03_00_00 + 10 * 3600, 840).expect("+14 00:00:00"),
        base_day + 1
    );

    // Fora da faixa [-840, 840] => Validation
    assert!(matches!(
        local_day_from_unix(utc_2026_12_03_00_00, -841),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        local_day_from_unix(utc_2026_12_03_00_00, 841),
        Err(CoreError::Validation(_))
    ));
}

#[tokio::test]
async fn streak_daily_session_and_daily_block_count_rules() {
    let day0_noon: i64 = 1_796_256_000 + 15 * 3600; // 2026-12-03 12:00 BRT
    let (services, clock) = make_services_with_clock(500, day0_noon).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "João".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("create");

    // daily_block_count: padrão 3, aceita 1..=6 (ADR-0019), rejeita 0 e >= 7
    let plan0 = services
        .get_daily_plan(&student.id, TZ_BRT)
        .await
        .expect("plan0");
    assert_eq!(plan0.planned_blocks, 3);
    assert_eq!(plan0.streak_days, 0);
    assert!(!plan0.practiced_today);
    assert_eq!(plan0.next_track, None);

    for valid in 1..=6 {
        assert_eq!(
            services.set_daily_block_count(valid).await.expect("set"),
            valid
        );
        assert_eq!(
            services
                .get_daily_plan(&student.id, TZ_BRT)
                .await
                .expect("plan")
                .planned_blocks,
            valid
        );
    }
    assert_eq!(services.set_daily_block_count(3).await.expect("set 3"), 3);
    assert!(matches!(
        services.set_daily_block_count(0).await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services.set_daily_block_count(7).await,
        Err(CoreError::Validation(_))
    ));

    // tz fora da faixa em start_block e get_daily_plan => Validation
    assert!(matches!(
        services
            .start_block(&student.id, Track::Addition, 900)
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services.get_daily_plan(&student.id, -900).await,
        Err(CoreError::Validation(_))
    ));

    // Dia 0: 2 blocos no mesmo dia => mesma sessão, ended_at atualizado, streak = 1
    complete_perfect_block(&services, &student.id, Track::Addition, TZ_BRT).await;
    clock.advance_seconds(600);
    complete_perfect_block(&services, &student.id, Track::Subtraction, TZ_BRT).await;

    let sessions_day0 = services
        .stores
        .sessions
        .list_by_student(&student.id)
        .await
        .expect("sessions day0");
    assert_eq!(sessions_day0.len(), 1);
    assert_ne!(
        sessions_day0[0].started_at,
        sessions_day0[0].ended_at.clone().unwrap_or_default()
    );

    let blocks_day0 = services
        .stores
        .blocks
        .list_all_by_student(&student.id)
        .await
        .expect("blocks day0");
    assert_eq!(blocks_day0.len(), 2);
    assert_eq!(
        blocks_day0[0].session_id.as_deref(),
        Some(sessions_day0[0].id.as_str())
    );
    assert_eq!(
        blocks_day0[1].session_id.as_deref(),
        Some(sessions_day0[0].id.as_str())
    );

    let plan_day0 = services
        .get_daily_plan(&student.id, TZ_BRT)
        .await
        .expect("plan day0");
    assert_eq!(plan_day0.completed_blocks, 2);
    assert_eq!(plan_day0.streak_days, 1);
    assert!(plan_day0.practiced_today);
    assert!(!plan_day0.session_completed);

    // Dia 1: sem praticar ainda => ontem mantém streak = 1 viva!
    clock.set(day0_noon + 86_400);
    let plan_day1_before = services
        .get_daily_plan(&student.id, TZ_BRT)
        .await
        .expect("plan day1 before");
    assert_eq!(plan_day1_before.streak_days, 1);
    assert!(!plan_day1_before.practiced_today);
    assert_eq!(plan_day1_before.completed_blocks, 0);

    // Pratica no Dia 1 => cria segunda sessão distinta, streak = 2
    complete_perfect_block(&services, &student.id, Track::Addition, TZ_BRT).await;
    let sessions_day1 = services
        .stores
        .sessions
        .list_by_student(&student.id)
        .await
        .expect("sessions day1");
    assert_eq!(sessions_day1.len(), 2);
    assert_eq!(
        services
            .get_daily_plan(&student.id, TZ_BRT)
            .await
            .expect("plan day1 after")
            .streak_days,
        2
    );

    // Dia 2: pratica 3 blocos => streak = 3 e session_completed = true (mas next_track continua calculado)
    clock.set(day0_noon + 2 * 86_400);
    complete_perfect_block(&services, &student.id, Track::Addition, TZ_BRT).await;
    clock.advance_seconds(60);
    complete_perfect_block(&services, &student.id, Track::Subtraction, TZ_BRT).await;
    clock.advance_seconds(60);
    complete_perfect_block(&services, &student.id, Track::Addition, TZ_BRT).await;
    let plan_day2 = services
        .get_daily_plan(&student.id, TZ_BRT)
        .await
        .expect("plan day2");
    assert_eq!(plan_day2.streak_days, 3);
    assert_eq!(plan_day2.completed_blocks, 3);
    assert!(plan_day2.session_completed);
    assert!(plan_day2.next_track.is_some());

    // Dia 4 (pulou Dia 3): buraco quebra streak => 0 antes de praticar, 1 após praticar
    clock.set(day0_noon + 4 * 86_400);
    assert_eq!(
        services
            .get_daily_plan(&student.id, TZ_BRT)
            .await
            .expect("gap zero")
            .streak_days,
        0
    );
    complete_perfect_block(&services, &student.id, Track::Addition, TZ_BRT).await;
    assert_eq!(
        services
            .get_daily_plan(&student.id, TZ_BRT)
            .await
            .expect("after gap 1")
            .streak_days,
        1
    );
}

#[tokio::test]
async fn next_track_selection_tie_breaks_no_consecutive_repeat_and_completed_exclusion() {
    let day0_noon: i64 = 1_796_256_000 + 15 * 3600;
    let (services, clock) = make_services_with_clock(900, day0_noon).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Clara".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create");

    // 1) Nenhuma trilha com progresso => next_track = None
    assert_eq!(
        services
            .get_daily_plan(&student.id, TZ_BRT)
            .await
            .expect("none")
            .next_track,
        None
    );

    let now_str = degrau_core::format_utc_rfc3339(day0_noon);

    // 2) Única elegível (addition) => mesmo praticada hoje, continua sendo escolhida
    complete_perfect_block(&services, &student.id, Track::Addition, TZ_BRT).await;
    assert_eq!(
        services
            .get_daily_plan(&student.id, TZ_BRT)
            .await
            .expect("single eligible")
            .next_track,
        Some(Track::Addition)
    );

    // 3) Adiciona subtraction (01) e multiplication (01) sem blocos (nunca praticadas)
    // Menor índice de etapa: sub.01 e mul.01 < add.02; empate (ambas nunca praticadas) => ordem fixa: subtraction < multiplication
    for track in [Track::Subtraction, Track::Multiplication] {
        services
            .stores
            .progress
            .upsert(&StudentProgressRecord {
                id: Uuid::now_v7().to_string(),
                student_id: student.id.clone(),
                track,
                current_stage_id: StageId::new(track, 1).expect("01"),
                consecutive_approvals: 0,
                time_goal_tightened: false,
                placed_by_placement: true,
                created_at: now_str.clone(),
                updated_at: now_str.clone(),
                deleted_at: None,
            })
            .await
            .expect("seed progress");
    }
    assert_eq!(
        services
            .get_daily_plan(&student.id, TZ_BRT)
            .await
            .expect("lowest stage + fixed order")
            .next_track,
        Some(Track::Subtraction)
    );

    // 4) Pratica subtraction hoje (avança para sub.02). Agora mul.01 é menor etapa, mas vamos colocar todas em 02
    // para testar desempate por prática mais antiga e exclusão da última trilha de hoje!
    clock.advance_seconds(120);
    complete_perfect_block(&services, &student.id, Track::Subtraction, TZ_BRT).await;
    services
        .stores
        .progress
        .upsert(&StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student.id.clone(),
            track: Track::Multiplication,
            current_stage_id: StageId::new(Track::Multiplication, 2).expect("mul.02"),
            consecutive_approvals: 0,
            time_goal_tightened: false,
            placed_by_placement: true,
            created_at: now_str.clone(),
            updated_at: now_str.clone(),
            deleted_at: None,
        })
        .await
        .expect("mul.02");

    // Todas elegíveis em etapa 02: add (praticada 120s atrás), sub (último bloco hoje -> excluída!), mul (nunca praticada!)
    // Nunca praticada vence prática mais antiga => multiplication
    assert_eq!(
        services
            .get_daily_plan(&student.id, TZ_BRT)
            .await
            .expect("never practiced wins")
            .next_track,
        Some(Track::Multiplication)
    );

    // 5) Pratica multiplication hoje => último bloco de hoje vira multiplication (excluída!).
    // Restam add (02, praticada há 120s) e sub (02, praticada mais recente) => prática mais antiga: addition!
    clock.advance_seconds(120);
    complete_perfect_block(&services, &student.id, Track::Multiplication, TZ_BRT).await;
    assert_eq!(
        services
            .get_daily_plan(&student.id, TZ_BRT)
            .await
            .expect("oldest practiced wins and excludes last today")
            .next_track,
        Some(Track::Addition)
    );

    // 6) Trilha concluída (division na etapa 05 com Advance) é excluída das elegíveis
    services
        .stores
        .progress
        .upsert(&StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student.id.clone(),
            track: Track::Division,
            current_stage_id: StageId::new(Track::Division, 5).expect("div.05"),
            consecutive_approvals: 1,
            time_goal_tightened: false,
            placed_by_placement: false,
            created_at: now_str.clone(),
            updated_at: now_str.clone(),
            deleted_at: None,
        })
        .await
        .expect("div.05");
    services
        .stores
        .blocks
        .insert_block_result(&BlockResultRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student.id.clone(),
            track: Track::Division,
            stage_id: StageId::new(Track::Division, 5).expect("div.05"),
            origin: BlockOrigin::Screen,
            session_id: None,
            worksheet_id: None,
            seed: "77".to_string(),
            question_count: 20,
            correct_count: 20,
            total_seconds: 100,
            avg_seconds_per_question: 5,
            outcome: Outcome::Advance,
            engine_version: ENGINE_VERSION,
            created_at: degrau_core::format_utc_rfc3339(day0_noon - 86_400),
            updated_at: degrau_core::format_utc_rfc3339(day0_noon - 86_400),
            deleted_at: None,
        })
        .await
        .expect("insert completed div block");

    let plan_with_completed = services
        .get_daily_plan(&student.id, TZ_BRT)
        .await
        .expect("plan with completed div");
    let div_track = plan_with_completed
        .tracks
        .iter()
        .find(|t| t.track == Track::Division)
        .expect("div track");
    assert!(div_track.track_completed);
    assert_ne!(plan_with_completed.next_track, Some(Track::Division));
}
