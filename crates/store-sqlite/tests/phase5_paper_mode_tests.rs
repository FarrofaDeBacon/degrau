use async_trait::async_trait;
use degrau_core::{
    check_answer, format_short_code, Answer, AttemptRecord, AuditStore, BlockOrigin,
    BlockResultRecord, BlockStore, CoreError, CoreServices, CreateStudentInput, FixedClock,
    FixedSeedSource, GradeAnswerItem, GradeMarkItem, GradeSubmission, Outcome, ProgressStore,
    Question, Result, SessionOrigin, SessionStore, SettingStore, StageId, StoreBundle,
    StudentProgressRecord, StudentStore, SubmittedAnswerInput, Track, TransactionManager,
    TxStoreBundle, WorksheetKind, WorksheetStatus, WorksheetStore,
};
use degrau_store_sqlite::{init_db, init_memory_db, sqlx, DbPool, SqliteExecutor, SqliteStore};
use std::sync::Arc;
use uuid::Uuid;

const TZ_BRT: i32 = -180;
const DAY0_NOON: i64 = 1_796_256_000 + 15 * 3600; // 2026-12-03 12:00 BRT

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

fn parse_expected_to_answer(expected: &str) -> Answer {
    if let Some((q, r)) = expected.split_once(" r ") {
        Answer::QuotientRemainder {
            quotient: q.trim().parse().expect("q"),
            remainder: r.trim().parse().expect("r"),
        }
    } else {
        Answer::Integer(expected.trim().parse().expect("int"))
    }
}

async fn make_env(seed: u64, initial_unix: i64) -> (CoreServices, Arc<FixedClock>, DbPool) {
    let pool = init_memory_db().await.expect("init_memory_db");
    let bundle = SqliteStore::new(pool.clone()).into_bundle();
    let clock = Arc::new(FixedClock::new(initial_unix));
    let services = CoreServices::with_seed_and_clock(
        bundle,
        Arc::new(FixedSeedSource::stepping(seed)),
        clock.clone(),
    );
    (services, clock, pool)
}

#[tokio::test]
async fn creation_validation_short_code_snapshot_immutability_and_dto_safety() {
    let (services, _clock, pool) = make_env(100, DAY0_NOON).await;

    let student = services
        .create_student(&CreateStudentInput {
            name: "Lucas".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create student");

    // count 0 e 6 => Validation sem gravar nada
    assert!(matches!(
        services
            .create_worksheets(&student.id, Track::Addition, None, 0)
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .create_worksheets(&student.id, Track::Addition, None, 6)
            .await,
        Err(CoreError::Validation(_))
    ));

    // Etapa inválida (trilha incompatível) => Validation sem gravar nada
    assert!(matches!(
        services
            .create_worksheets(
                &student.id,
                Track::Addition,
                Some(StageId::new(Track::Division, 1).expect("div.01")),
                1
            )
            .await,
        Err(CoreError::Validation(_))
    ));

    // Aluno inexistente => Validation sem gravar nada
    assert!(matches!(
        services
            .create_worksheets(&Uuid::now_v7().to_string(), Track::Addition, None, 1)
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(services
        .list_worksheets(&student.id, None)
        .await
        .expect("empty list")
        .is_empty());

    // Criação válida de 5 folhas (addition.09 = 3 dígitos + 3 dígitos para respostas > 100)
    let stage9 = StageId::new(Track::Addition, 9).expect("add.09");
    let batch = services
        .create_worksheets(&student.id, Track::Addition, Some(stage9.clone()), 5)
        .await
        .expect("create 5 worksheets");
    assert_eq!(batch.len(), 5);
    assert_eq!(batch[0].short_code, "F-0001");
    assert_eq!(batch[1].short_code, "F-0002");
    assert_eq!(batch[4].short_code, "F-0005");
    assert_eq!(format_short_code(10_000), "F-10000");

    // Snapshot imutável: altera `seed` diretamente no SQLite e confirma get_worksheet_for_print idêntico
    let ws_id = batch[0].worksheet_id.clone();
    let before_print = services
        .get_worksheet_for_print(&ws_id)
        .await
        .expect("print before");
    sqlx::query("UPDATE worksheet SET seed = '999999999999' WHERE id = ?")
        .bind(&ws_id)
        .execute(&pool)
        .await
        .expect("tamper seed");
    let after_print = services
        .get_worksheet_for_print(&ws_id)
        .await
        .expect("print after");
    assert_eq!(before_print, after_print);

    // DTO de impressão serializado NÃO contém "answer", "expected_display", "error_tags" nem o valor de nenhuma resposta
    let key = services.get_answer_key(&ws_id).await.expect("answer key");
    assert_eq!(key.items.len(), 20);
    let raw_json = serde_json::to_string(&before_print).expect("serialize printable");
    assert!(!raw_json.contains("\"answer\""));
    assert!(!raw_json.contains("expected_display"));
    assert!(!raw_json.contains("error_tags"));
    let parsed_json: serde_json::Value = serde_json::from_str(&raw_json).expect("parse json");
    let q_arr = parsed_json["questions"]
        .as_array()
        .expect("questions array");
    for (idx, q_val) in q_arr.iter().enumerate() {
        let expected_str = &key.items[idx].expected_display;
        for (field_name, field_val) in q_val.as_object().expect("q obj") {
            assert_ne!(field_name, "answer");
            assert_ne!(field_name, "expected_display");
            assert_ne!(field_name, "error_tags");
            if let Some(s) = field_val.as_str() {
                assert_ne!(
                    s, expected_str,
                    "Campo '{field_name}' não pode conter a resposta '{expected_str}'"
                );
            }
        }
    }

    // get_answer_key confere com check_answer para todos os itens (incluindo divisão com resto!)
    let div3 = StageId::new(Track::Division, 3).expect("div.03");
    let div_batch = services
        .create_worksheets(&student.id, Track::Division, Some(div3), 1)
        .await
        .expect("create div.03");
    let div_print = services
        .get_worksheet_for_print(&div_batch[0].worksheet_id)
        .await
        .expect("div print");
    let div_key = services
        .get_answer_key(&div_batch[0].worksheet_id)
        .await
        .expect("div key");
    assert_eq!(div_print.questions.len(), 20);
    assert_eq!(div_key.items.len(), 20);
    for (pq, ki) in div_print.questions.iter().zip(&div_key.items) {
        let q = Question {
            stage_id: ki.stage_id.clone(),
            prompt: pq.prompt.clone(),
            answer: parse_expected_to_answer(&ki.expected_display),
            error_tags: vec![],
            layout: pq.layout,
        };
        assert!(check_answer(&q, &ki.expected_display));
        assert!(check_answer(&q, &solve_prompt(&pq.prompt)));
    }

    // mark_worksheet_printed incrementa printed_count
    let printed = services
        .mark_worksheet_printed(&ws_id)
        .await
        .expect("mark printed");
    assert_eq!(printed.printed_count, 1);

    // Aluno arquivado => Validation sem gravar nada
    services
        .archive_student(&student.id)
        .await
        .expect("archive");
    assert!(matches!(
        services
            .create_worksheets(&student.id, Track::Addition, None, 1)
            .await,
        Err(CoreError::Validation(_))
    ));
}

#[tokio::test]
async fn grade_answers_marks_thresholds_tightened_progress_applied_and_validation_errors() {
    let (services, clock, _pool) = make_env(300, DAY0_NOON).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Bia".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("create Bia");
    let other_student = services
        .create_student(&CreateStudentInput {
            name: "Caio".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create Caio");

    // 1) Aluno sem registro de progresso prévio na trilha: 18/20 com tempo ok (200s <= 240s) => Advance (01 -> 02)
    let w1 = services
        .create_worksheets(&student.id, Track::Addition, None, 1)
        .await
        .expect("w1")
        .pop()
        .expect("one");
    let k1 = services.get_answer_key(&w1.worksheet_id).await.expect("k1");

    // Validações que NÃO gravam nada: 19 itens, posição duplicada, total_seconds 0 e 7201, tz inválido, outro aluno, folha inexistente
    let valid_answers: Vec<GradeAnswerItem> = k1
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| GradeAnswerItem {
            position: item.position,
            given_answer: if i < 18 {
                item.expected_display.clone()
            } else {
                String::new() // Resposta vazia = errada
            },
        })
        .collect();
    assert!(matches!(
        services
            .grade_worksheet(
                &student.id,
                &w1.worksheet_id,
                &GradeSubmission::Answers {
                    answers: valid_answers[..19].to_vec(),
                },
                200,
                TZ_BRT
            )
            .await,
        Err(CoreError::Validation(_))
    ));
    let mut dup_answers = valid_answers.clone();
    dup_answers[19].position = 1;
    assert!(matches!(
        services
            .grade_worksheet(
                &student.id,
                &w1.worksheet_id,
                &GradeSubmission::Answers {
                    answers: dup_answers,
                },
                200,
                TZ_BRT
            )
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .grade_worksheet(
                &student.id,
                &w1.worksheet_id,
                &GradeSubmission::Answers {
                    answers: valid_answers.clone(),
                },
                0,
                TZ_BRT
            )
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .grade_worksheet(
                &student.id,
                &w1.worksheet_id,
                &GradeSubmission::Answers {
                    answers: valid_answers.clone(),
                },
                7201,
                TZ_BRT
            )
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .grade_worksheet(
                &student.id,
                &w1.worksheet_id,
                &GradeSubmission::Answers {
                    answers: valid_answers.clone(),
                },
                200,
                900
            )
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .grade_worksheet(
                &other_student.id,
                &w1.worksheet_id,
                &GradeSubmission::Answers {
                    answers: valid_answers.clone(),
                },
                200,
                TZ_BRT
            )
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .grade_worksheet(
                &student.id,
                &Uuid::now_v7().to_string(),
                &GradeSubmission::Answers {
                    answers: valid_answers.clone(),
                },
                200,
                TZ_BRT
            )
            .await,
        Err(CoreError::NotFound(_))
    ));

    // Submissão válida: 18/20 (2 vazias = erradas) com 200s => Advance para addition.02
    let res1 = services
        .grade_worksheet(
            &student.id,
            &w1.worksheet_id,
            &GradeSubmission::Answers {
                answers: valid_answers.clone(),
            },
            200,
            TZ_BRT,
        )
        .await
        .expect("grade w1");
    assert!(res1.progress_applied);
    assert_eq!(res1.evaluation.outcome, Outcome::Advance);
    assert_eq!(res1.evaluation.accuracy_percent, 90);
    assert_eq!(
        res1.evaluation.next_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    assert_eq!(res1.review.len(), 2);

    // Submissão em folha já graded => Conflict sem gravar segundo bloco
    assert!(matches!(
        services
            .grade_worksheet(
                &student.id,
                &w1.worksheet_id,
                &GradeSubmission::Answers {
                    answers: valid_answers,
                },
                200,
                TZ_BRT
            )
            .await,
        Err(CoreError::Conflict(_))
    ));

    // 2) Folha de etapa diferente da atual (addition.01 enquanto aluno está em addition.02) => progress_applied = false
    let w_old = services
        .create_worksheets(
            &student.id,
            Track::Addition,
            Some(StageId::new(Track::Addition, 1).expect("add.01")),
            1,
        )
        .await
        .expect("w_old")
        .pop()
        .expect("one");
    let marks_20: Vec<GradeMarkItem> = (1..=20)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: true,
            not_done: false,
        })
        .collect();
    let res_old = services
        .grade_worksheet(
            &student.id,
            &w_old.worksheet_id,
            &GradeSubmission::Marks { marks: marks_20 },
            150,
            TZ_BRT,
        )
        .await
        .expect("grade w_old");
    assert!(!res_old.progress_applied);
    // Progresso continua em addition.02, mas block_result e 20 attempts foram gravados
    let prog_after_old = services
        .stores
        .progress
        .get_by_student_and_track(&student.id, Track::Addition)
        .await
        .expect("prog")
        .expect("exists");
    assert_eq!(
        prog_after_old.current_stage_id,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    let recent_blocks = services
        .stores
        .blocks
        .list_all_by_student(&student.id)
        .await
        .expect("blocks");
    assert_eq!(recent_blocks.len(), 2);
    let old_attempts = services
        .stores
        .blocks
        .list_attempts(&recent_blocks[0].id)
        .await
        .expect("attempts");
    assert_eq!(old_attempts.len(), 20);
    assert!(old_attempts.iter().all(|a| a.elapsed_ms.is_none()
        && a.given_answer.is_none()
        && a.origin == BlockOrigin::Paper));

    // 3) Limiares em addition.02: 17/20 => Repeat, 16/20 => Repeat, 20/20 lento (250s > 240s) => Repeat, 15/20 => Regress (02 -> 01)
    for (hits, secs, expected_outcome) in [
        (17_u32, 180_u32, Outcome::Repeat),
        (16, 180, Outcome::Repeat),
        (20, 250, Outcome::Repeat),
        (15, 180, Outcome::Regress),
    ] {
        clock.advance_seconds(60);
        let ws = services
            .create_worksheets(&student.id, Track::Addition, None, 1)
            .await
            .expect("ws")
            .pop()
            .expect("one");
        let marks: Vec<GradeMarkItem> = (1..=20)
            .map(|pos| GradeMarkItem {
                position: pos,
                correct: pos <= hits,
                not_done: false,
            })
            .collect();
        let res = services
            .grade_worksheet(
                &student.id,
                &ws.worksheet_id,
                &GradeSubmission::Marks { marks },
                secs,
                TZ_BRT,
            )
            .await
            .expect("grade threshold");
        assert!(res.progress_applied);
        assert_eq!(res.evaluation.outcome, expected_outcome);
    }

    // 4) Meta apertada (time_goal_tightened = true): em addition.01..04, meta cai de 12s (240s) para 10s (200s)
    // Força 3 avanços seguidos para ativar tightened, depois testa 20/20 em 210s => Repeat!
    for _ in 0..3 {
        clock.advance_seconds(60);
        let ws = services
            .create_worksheets(&student.id, Track::Addition, None, 1)
            .await
            .expect("ws adv")
            .pop()
            .expect("one");
        let marks: Vec<GradeMarkItem> = (1..=20)
            .map(|pos| GradeMarkItem {
                position: pos,
                correct: true,
                not_done: false,
            })
            .collect();
        let res = services
            .grade_worksheet(
                &student.id,
                &ws.worksheet_id,
                &GradeSubmission::Marks { marks },
                150,
                TZ_BRT,
            )
            .await
            .expect("advance");
        assert_eq!(res.evaluation.outcome, Outcome::Advance);
    }
    let tightened_ws = services
        .create_worksheets(&student.id, Track::Addition, None, 1)
        .await
        .expect("ws tight")
        .pop()
        .expect("one");
    let marks_all_ok: Vec<GradeMarkItem> = (1..=20)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: true,
            not_done: false,
        })
        .collect();
    let res_tight = services
        .grade_worksheet(
            &student.id,
            &tightened_ws.worksheet_id,
            &GradeSubmission::Marks {
                marks: marks_all_ok,
            },
            210, // <= 240s normal, mas > 200s tightened!
            TZ_BRT,
        )
        .await
        .expect("grade tightened");
    assert_eq!(res_tight.evaluation.goal_seconds, 10);
    assert_eq!(res_tight.evaluation.outcome, Outcome::Repeat);
}

#[tokio::test]
async fn mixed_session_and_daily_plan_streak_count_paper_blocks() {
    let (services, clock, _pool) = make_env(400, DAY0_NOON).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Duda".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create");

    // Dia 0: 1 bloco na TELA + 1 folha no PAPEL => sessão única com origin = Mixed, completed_blocks = 2, streak = 1
    let started = services
        .start_block(&student.id, Track::Addition, TZ_BRT)
        .await
        .expect("start screen");
    let screen_answers: Vec<SubmittedAnswerInput> = started
        .questions
        .iter()
        .map(|q| SubmittedAnswerInput {
            position: q.position,
            given_answer: solve_prompt(&q.prompt),
            elapsed_ms: 3_000,
        })
        .collect();
    services
        .submit_block(&started.block_id, &screen_answers)
        .await
        .expect("submit screen");

    clock.advance_seconds(300);
    let ws_day0 = services
        .create_worksheets(&student.id, Track::Subtraction, None, 1)
        .await
        .expect("ws day0")
        .pop()
        .expect("one");
    let marks: Vec<GradeMarkItem> = (1..=20)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: true,
            not_done: false,
        })
        .collect();
    services
        .grade_worksheet(
            &student.id,
            &ws_day0.worksheet_id,
            &GradeSubmission::Marks {
                marks: marks.clone(),
            },
            140,
            TZ_BRT,
        )
        .await
        .expect("grade day0");

    let sessions = services
        .stores
        .sessions
        .list_by_student(&student.id)
        .await
        .expect("sessions");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].origin, SessionOrigin::Mixed);

    let plan_day0 = services
        .get_daily_plan(&student.id, TZ_BRT)
        .await
        .expect("plan day0");
    assert_eq!(plan_day0.completed_blocks, 2);
    assert_eq!(plan_day0.streak_days, 1);

    // Dia 1: somente 1 folha de papel corrigida => streak sobe para 2!
    clock.set(DAY0_NOON + 86_400);
    let ws_day1 = services
        .create_worksheets(&student.id, Track::Addition, None, 1)
        .await
        .expect("ws day1")
        .pop()
        .expect("one");
    services
        .grade_worksheet(
            &student.id,
            &ws_day1.worksheet_id,
            &GradeSubmission::Marks { marks },
            140,
            TZ_BRT,
        )
        .await
        .expect("grade day1");

    let plan_day1 = services
        .get_daily_plan(&student.id, TZ_BRT)
        .await
        .expect("plan day1");
    assert_eq!(plan_day1.completed_blocks, 1);
    assert_eq!(plan_day1.streak_days, 2);
}

#[tokio::test]
async fn placement_worksheet_all_tracks_and_scenarios_without_block_results() {
    let (services, _clock, _pool) = make_env(500, DAY0_NOON).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Eva".to_string(),
            birth_year: Some(2014),
        })
        .await
        .expect("create");

    // 1) Quantidade = 4 × etapas para as 4 trilhas e ordem contígua das etapas, stage_id nulo na folha
    for (track, expected_q) in [
        (Track::Addition, 36_u32),
        (Track::Subtraction, 36),
        (Track::Multiplication, 28),
        (Track::Division, 20),
    ] {
        let ws = services
            .create_placement_worksheet(&student.id, track)
            .await
            .expect("create placement");
        assert_eq!(ws.kind, WorksheetKind::Placement);
        assert_eq!(ws.stage_id, None);
        assert_eq!(ws.question_count, expected_q);

        let key = services
            .get_answer_key(&ws.worksheet_id)
            .await
            .expect("key");
        assert_eq!(key.items.len(), expected_q as usize);
        for (idx, item) in key.items.iter().enumerate() {
            let expected_stage_num = (idx / 4) as u8 + 1;
            assert_eq!(
                item.stage_id,
                StageId::new(track, expected_stage_num).expect("stage")
            );
        }
    }

    // 2) Cenário A: tudo certo em Divisão (5 etapas) => last_mastered = div.05, placed = div.04
    let pending = services
        .list_worksheets(&student.id, Some(WorksheetStatus::Pending))
        .await
        .expect("pending");
    let div_ws = pending
        .iter()
        .find(|w| w.track == Track::Division)
        .expect("div ws");
    let div_key = services
        .get_answer_key(&div_ws.worksheet_id)
        .await
        .expect("div key");
    let all_right: Vec<GradeAnswerItem> = div_key
        .items
        .iter()
        .map(|i| GradeAnswerItem {
            position: i.position,
            given_answer: i.expected_display.clone(),
        })
        .collect();
    let res_all = services
        .grade_placement_worksheet(
            &student.id,
            &div_ws.worksheet_id,
            &GradeSubmission::Answers { answers: all_right },
        )
        .await
        .expect("grade div all right");
    assert_eq!(
        res_all.last_mastered,
        Some(StageId::new(Track::Division, 5).expect("div.05"))
    );
    assert_eq!(
        res_all.placed_stage,
        StageId::new(Track::Division, 4).expect("div.04")
    );

    // 3) Cenário B: falha na 3ª etapa em Multiplicação (etapas 1 e 2 com 4/4, etapa 3 com 2/4) => last_mastered = mul.02, placed = mul.01
    let mul_ws = pending
        .iter()
        .find(|w| w.track == Track::Multiplication)
        .expect("mul ws");
    let marks_fail_3: Vec<GradeMarkItem> = (1..=28)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos <= 10, // st1: 4, st2: 4, st3: 2 (<=2 para!), st4+: 0
            not_done: false,
        })
        .collect();
    let res_f3 = services
        .grade_placement_worksheet(
            &student.id,
            &mul_ws.worksheet_id,
            &GradeSubmission::Marks {
                marks: marks_fail_3,
            },
        )
        .await
        .expect("grade mul fail 3");
    assert_eq!(
        res_f3.last_mastered,
        Some(StageId::new(Track::Multiplication, 2).expect("mul.02"))
    );
    assert_eq!(
        res_f3.placed_stage,
        StageId::new(Track::Multiplication, 1).expect("mul.01")
    );

    // 4) Cenário C: falha na 1ª etapa em Subtração (2/4 na etapa 1) => last_mastered = None, placed = sub.01
    let sub_ws = pending
        .iter()
        .find(|w| w.track == Track::Subtraction)
        .expect("sub ws");
    let marks_fail_1: Vec<GradeMarkItem> = (1..=36)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos <= 2,
            not_done: false,
        })
        .collect();
    let res_f1 = services
        .grade_placement_worksheet(
            &student.id,
            &sub_ws.worksheet_id,
            &GradeSubmission::Marks {
                marks: marks_fail_1,
            },
        )
        .await
        .expect("grade sub fail 1");
    assert_eq!(res_f1.last_mastered, None);
    assert_eq!(
        res_f1.placed_stage,
        StageId::new(Track::Subtraction, 1).expect("sub.01")
    );

    // 5) Cenário D: mistura em Soma (st1: 4/4, st2: 3/4, st3: 4/4, st4: 2/4, st5: 4/4) => para na 4ª, last_mastered = add.03, placed = add.02
    let add_ws = pending
        .iter()
        .find(|w| w.track == Track::Addition)
        .expect("add ws");
    let marks_mix: Vec<GradeMarkItem> = (1..=36)
        .map(|pos| {
            let stage_idx = (pos - 1) / 4; // 0-based
            let in_stage = (pos - 1) % 4;
            let ok = match stage_idx {
                0 => true,         // 4/4
                1 => in_stage < 3, // 3/4
                2 => true,         // 4/4
                3 => in_stage < 2, // 2/4 (para aqui!)
                _ => true,         // 4/4 (ignorado após parada)
            };
            GradeMarkItem {
                position: pos,
                correct: ok,
                not_done: false,
            }
        })
        .collect();
    let res_mix = services
        .grade_placement_worksheet(
            &student.id,
            &add_ws.worksheet_id,
            &GradeSubmission::Marks { marks: marks_mix },
        )
        .await
        .expect("grade add mix");
    assert_eq!(
        res_mix.last_mastered,
        Some(StageId::new(Track::Addition, 3).expect("add.03"))
    );
    assert_eq!(
        res_mix.placed_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );

    // Verifica student_progress gravado com placed_by_placement = true e ZERO block_result criados
    let prog = services
        .stores
        .progress
        .get_by_student_and_track(&student.id, Track::Addition)
        .await
        .expect("prog")
        .expect("exists");
    assert!(prog.placed_by_placement);
    assert_eq!(prog.consecutive_approvals, 0);
    assert!(!prog.time_goal_tightened);
    assert!(services
        .stores
        .blocks
        .list_all_by_student(&student.id)
        .await
        .expect("no blocks")
        .is_empty());
}

struct FailingGradeBlockStore {
    tx_store: Arc<SqliteStore>,
}

#[async_trait]
impl BlockStore for FailingGradeBlockStore {
    async fn insert_block_result(&self, result: &BlockResultRecord) -> Result<BlockResultRecord> {
        self.tx_store.insert_block_result(result).await
    }
    async fn insert_attempts(&self, attempts: &[AttemptRecord]) -> Result<()> {
        if attempts.len() >= 5 {
            self.tx_store.insert_attempts(&attempts[..5]).await?;
        }
        Err(CoreError::Database(
            "Falha injetada na correção".to_string(),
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

struct FailingGradeTxBundle {
    tx: Arc<
        tokio::sync::Mutex<
            Option<
                degrau_store_sqlite::sqlx::Transaction<'static, degrau_store_sqlite::sqlx::Sqlite>,
            >,
        >,
    >,
    tx_store: Arc<SqliteStore>,
    failing_blocks: FailingGradeBlockStore,
}

#[async_trait]
impl TxStoreBundle for FailingGradeTxBundle {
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

struct FailingGradeTxManager {
    pool: DbPool,
}

#[async_trait]
impl TransactionManager for FailingGradeTxManager {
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
        Ok(Box::new(FailingGradeTxBundle {
            tx: tx_mutex,
            tx_store: tx_store.clone(),
            failing_blocks: FailingGradeBlockStore { tx_store },
        }))
    }
}

#[tokio::test]
async fn rollback_on_injected_failure_keeps_worksheet_pending_and_writes_nothing() {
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
        tx_manager: Some(Arc::new(FailingGradeTxManager { pool })),
    };

    let services = CoreServices::with_seed_and_clock(
        failing_bundle,
        Arc::new(FixedSeedSource::stepping(600)),
        Arc::new(FixedClock::new(DAY0_NOON)),
    );
    let student = services
        .create_student(&CreateStudentInput {
            name: "Gabriel".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create");
    let ws = services
        .create_worksheets(&student.id, Track::Multiplication, None, 1)
        .await
        .expect("create ws")
        .pop()
        .expect("one");

    let marks: Vec<GradeMarkItem> = (1..=20)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: true,
            not_done: false,
        })
        .collect();
    let err = services
        .grade_worksheet(
            &student.id,
            &ws.worksheet_id,
            &GradeSubmission::Marks { marks },
            150,
            TZ_BRT,
        )
        .await;
    assert!(err.is_err());

    // Folha continua pending, zero block_result, zero progress, zero session
    let stored_ws = real_bundle
        .worksheets
        .find_by_id(&ws.worksheet_id)
        .await
        .expect("find ws")
        .expect("exists");
    assert_eq!(stored_ws.status, WorksheetStatus::Pending);
    assert_eq!(stored_ws.graded_at, None);
    assert!(real_bundle
        .blocks
        .list_all_by_student(&student.id)
        .await
        .expect("no blocks")
        .is_empty());
    assert!(real_bundle
        .progress
        .get_by_student_and_track(&student.id, Track::Multiplication)
        .await
        .expect("no prog")
        .is_none());
    assert!(real_bundle
        .sessions
        .list_by_student(&student.id)
        .await
        .expect("no sessions")
        .is_empty());
}

#[tokio::test]
async fn worksheet_persistence_survives_closing_and_reopening_sqlite_file() {
    let temp_dir = std::env::temp_dir().join(format!("degrau_ws_persist_{}", Uuid::now_v7()));
    std::fs::create_dir_all(&temp_dir).expect("mkdir");
    let db_path = temp_dir.join("degrau.db");

    let student_id;
    let worksheet_id;
    let original_print;

    {
        let pool = init_db(&db_path).await.expect("init_db 1");
        let bundle = SqliteStore::new(pool.clone()).into_bundle();
        let services = CoreServices::with_seed_and_clock(
            bundle,
            Arc::new(FixedSeedSource::stepping(777)),
            Arc::new(FixedClock::new(DAY0_NOON)),
        );

        let student = services
            .create_student(&CreateStudentInput {
                name: "Helena".to_string(),
                birth_year: Some(2016),
            })
            .await
            .expect("create");
        student_id = student.id.clone();

        let ws = services
            .create_worksheets(&student_id, Track::Addition, None, 1)
            .await
            .expect("create ws")
            .pop()
            .expect("one");
        worksheet_id = ws.worksheet_id.clone();
        original_print = services
            .get_worksheet_for_print(&worksheet_id)
            .await
            .expect("print 1");
        services
            .mark_worksheet_printed(&worksheet_id)
            .await
            .expect("printed");

        let key = services.get_answer_key(&worksheet_id).await.expect("key");
        let answers: Vec<GradeAnswerItem> = key
            .items
            .iter()
            .map(|i| GradeAnswerItem {
                position: i.position,
                given_answer: i.expected_display.clone(),
            })
            .collect();
        services
            .grade_worksheet(
                &student_id,
                &worksheet_id,
                &GradeSubmission::Answers { answers },
                160,
                TZ_BRT,
            )
            .await
            .expect("grade");

        pool.close().await;
    }

    {
        let pool = init_db(&db_path).await.expect("init_db 2");
        let bundle = SqliteStore::new(pool.clone()).into_bundle();
        let services = CoreServices::new(bundle.clone());

        let reopened_print = services
            .get_worksheet_for_print(&worksheet_id)
            .await
            .expect("print 2");
        assert_eq!(reopened_print, original_print);

        let list = services
            .list_worksheets(&student_id, Some(WorksheetStatus::Graded))
            .await
            .expect("list graded");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].short_code, "F-0001");
        assert_eq!(list[0].printed_count, 1);
        assert!(list[0].graded_at.is_some());

        let blocks = bundle
            .blocks
            .list_all_by_student(&student_id)
            .await
            .expect("blocks");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].origin, BlockOrigin::Paper);
        assert_eq!(
            blocks[0].worksheet_id.as_deref(),
            Some(worksheet_id.as_str())
        );

        let attempts = bundle
            .blocks
            .list_attempts(&blocks[0].id)
            .await
            .expect("attempts");
        assert_eq!(attempts.len(), 20);

        let prog: StudentProgressRecord = bundle
            .progress
            .get_by_student_and_track(&student_id, Track::Addition)
            .await
            .expect("prog")
            .expect("exists");
        assert_eq!(
            prog.current_stage_id,
            StageId::new(Track::Addition, 2).expect("add.02")
        );

        pool.close().await;
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}
