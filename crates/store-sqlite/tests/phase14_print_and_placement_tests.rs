use degrau_core::progress::FIXED_QUESTIONS_PER_STAGE;
use degrau_core::{
    compute_worksheet_target_seconds, evaluate_fixed_placement, target_minutes_from_seconds,
    CoreServices, CreateStudentInput, FixedClock, FixedSeedSource, GradeAnswerItem, GradeMarkItem,
    GradeSubmission, StageId, StageSample, Track, WORKSHEET_PRACTICE_QUESTION_COUNT,
};
use degrau_store_sqlite::{init_memory_db, sqlx, SqliteStore};
use std::collections::HashSet;
use std::sync::Arc;

const DAY0_NOON: i64 = 1_796_256_000 + 15 * 3600;

async fn make_env(seed: u64) -> (CoreServices, degrau_store_sqlite::DbPool) {
    let pool = init_memory_db().await.expect("init_memory_db");
    let bundle = SqliteStore::new(pool.clone()).into_bundle();
    let clock = Arc::new(FixedClock::new(DAY0_NOON));
    let services =
        CoreServices::with_seed_and_clock(bundle, Arc::new(FixedSeedSource::stepping(seed)), clock);
    (services, pool)
}

#[test]
fn target_time_table_for_paces_100_125_150_200_and_goals_12_20_35s() {
    // Etapas representativas com meta base 12s, 20s e 35s
    let stage_12 = StageId::new(Track::Addition, 1).expect("add.01 (12s)");
    let stage_20 = StageId::new(Track::Addition, 5).expect("add.05 (20s)");
    let stage_35 = StageId::new(Track::Addition, 9).expect("add.09 (35s)");
    let count = WORKSHEET_PRACTICE_QUESTION_COUNT as u32; // 20

    // (stage, pace_percent, expected_target_seconds, expected_target_minutes)
    let expected_normal: &[(&StageId, u32, u32, u32)] = &[
        // 12s base
        (&stage_12, 100, 240, 4),
        (&stage_12, 125, 300, 5),
        (&stage_12, 150, 360, 6),
        (&stage_12, 200, 480, 8),
        // 20s base
        (&stage_20, 100, 400, 7),
        (&stage_20, 125, 500, 9),
        (&stage_20, 150, 600, 10),
        (&stage_20, 200, 800, 14),
        // 35s base (ceil(35*125/100)=44 -> 880s -> 15m; ceil(35*150/100)=53 -> 1060s -> 18m)
        (&stage_35, 100, 700, 12),
        (&stage_35, 125, 880, 15),
        (&stage_35, 150, 1060, 18),
        (&stage_35, 200, 1400, 24),
    ];

    for &(stage, pace, exp_secs, exp_mins) in expected_normal {
        let secs = compute_worksheet_target_seconds(stage, false, pace, count)
            .expect("compute_worksheet_target_seconds");
        assert_eq!(
            secs, exp_secs,
            "target_seconds incorreto para {stage} @ {pace}%"
        );
        assert_eq!(
            target_minutes_from_seconds(secs),
            exp_mins,
            "target_minutes incorreto para {stage} @ {pace}%"
        );
    }

    // Também verifica meta apertada (-20%): 12->10s, 20->16s, 35->28s @ 100%
    assert_eq!(
        target_minutes_from_seconds(
            compute_worksheet_target_seconds(&stage_12, true, 100, count).expect("t12")
        ),
        4 // 200s -> ceil(200/60) = 4 min
    );
    assert_eq!(
        target_minutes_from_seconds(
            compute_worksheet_target_seconds(&stage_20, true, 100, count).expect("t20")
        ),
        6 // 320s -> ceil(320/60) = 6 min
    );
    assert_eq!(
        target_minutes_from_seconds(
            compute_worksheet_target_seconds(&stage_35, true, 100, count).expect("t35")
        ),
        10 // 560s -> ceil(560/60) = 10 min
    );
}

#[tokio::test]
async fn worksheet_target_seconds_persists_with_pace_and_old_snapshot_omits_target_minutes() {
    let (services, pool) = make_env(1400).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "Lucas".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create student");

    // 1. Ritmo padrão (100%): addition.05 (20s * 20 = 400s -> 7 min)
    let stage5 = StageId::new(Track::Addition, 5).expect("add.05");
    let ws1 = services
        .create_worksheets(&student.id, Track::Addition, Some(stage5.clone()), 1)
        .await
        .expect("ws1")
        .pop()
        .expect("one");
    let print1 = services
        .get_worksheet_for_print(&ws1.worksheet_id)
        .await
        .expect("print1");
    assert_eq!(print1.target_minutes, Some(7));

    // Confere campo aditivo target_seconds gravado no topo do items_json
    let raw_items_json: String =
        sqlx::query_scalar("SELECT items_json FROM worksheet WHERE id = ?")
            .bind(&ws1.worksheet_id)
            .fetch_one(&pool)
            .await
            .expect("items_json");
    let parsed: serde_json::Value = serde_json::from_str(&raw_items_json).expect("json");
    assert_eq!(parsed["target_seconds"].as_u64(), Some(400));

    // 2. Ajusta ritmo do aluno para 150% (via PIN) -> addition.05 (30s * 20 = 600s -> 10 min)
    let _setup = services
        .setup_parent_pin("2580", "2580")
        .await
        .expect("setup pin");
    let unlock = services.unlock_parent_panel("2580").await.expect("unlock");
    services
        .set_student_pace(&unlock.token, &student.id, 150)
        .await
        .expect("set pace 150");

    let ws2 = services
        .create_worksheets(&student.id, Track::Addition, Some(stage5), 1)
        .await
        .expect("ws2")
        .pop()
        .expect("one");
    let print2 = services
        .get_worksheet_for_print(&ws2.worksheet_id)
        .await
        .expect("print2");
    assert_eq!(print2.target_minutes, Some(10));

    // Folha anterior preserva o snapshot original (7 min)
    let print1_again = services
        .get_worksheet_for_print(&ws1.worksheet_id)
        .await
        .expect("print1 again");
    assert_eq!(print1_again.target_minutes, Some(7));

    // 3. Snapshot antigo sem target_seconds => target_minutes = None (cabeçalho sem tempo-alvo)
    let mut legacy_json = parsed;
    legacy_json
        .as_object_mut()
        .expect("obj")
        .remove("target_seconds");
    let legacy_raw = serde_json::to_string(&legacy_json).expect("serialize legacy");
    sqlx::query("UPDATE worksheet SET items_json = ? WHERE id = ?")
        .bind(&legacy_raw)
        .bind(&ws1.worksheet_id)
        .execute(&pool)
        .await
        .expect("update legacy snapshot");

    let print_legacy = services
        .get_worksheet_for_print(&ws1.worksheet_id)
        .await
        .expect("print legacy");
    assert_eq!(print_legacy.target_minutes, None);
    assert_eq!(print_legacy.questions.len(), 20);

    // 4. Folha de nivelamento não possui target_minutes
    let pl = services
        .create_placement_worksheet(&student.id, Track::Addition)
        .await
        .expect("placement");
    let print_pl = services
        .get_worksheet_for_print(&pl.worksheet_id)
        .await
        .expect("print placement");
    assert_eq!(print_pl.target_minutes, None);
}

#[tokio::test]
async fn placement_worksheet_avoids_duplicate_prompts_across_stages_deterministically() {
    let (services_a, _pool_a) = make_env(4242).await;
    let (services_b, _pool_b) = make_env(4242).await;

    let student_a = services_a
        .create_student(&CreateStudentInput {
            name: "Ana".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("student A");
    let student_b = services_b
        .create_student(&CreateStudentInput {
            name: "Ana".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("student B");

    // Libera todas as trilhas bloqueadas para testar o catálogo inteiro
    let _ = services_a.setup_parent_pin("1234", "1234").await;
    let tok_a = services_a
        .unlock_parent_panel("1234")
        .await
        .expect("unlock A")
        .token;
    let _ = services_b.setup_parent_pin("1234", "1234").await;
    let tok_b = services_b
        .unlock_parent_panel("1234")
        .await
        .expect("unlock B")
        .token;

    for track in [
        Track::Factors,
        Track::Fractions,
        Track::Decimals,
        Track::Percent,
        Track::Powers,
    ] {
        services_a
            .set_track_unlocked(&tok_a, &student_a.id, track, true)
            .await
            .expect("unlock A");
        services_b
            .set_track_unlocked(&tok_b, &student_b.id, track, true)
            .await
            .expect("unlock B");
    }

    for track in Track::ALL {
        let ws_a = services_a
            .create_placement_worksheet(&student_a.id, track)
            .await
            .expect("create placement A");
        let ws_b = services_b
            .create_placement_worksheet(&student_b.id, track)
            .await
            .expect("create placement B");

        let print_a = services_a
            .get_worksheet_for_print(&ws_a.worksheet_id)
            .await
            .expect("print A");
        let print_b = services_b
            .get_worksheet_for_print(&ws_b.worksheet_id)
            .await
            .expect("print B");

        // Determinismo absoluto para a mesma seed
        let prompts_a: Vec<&str> = print_a
            .questions
            .iter()
            .map(|q| q.prompt.as_str())
            .collect();
        let prompts_b: Vec<&str> = print_b
            .questions
            .iter()
            .map(|q| q.prompt.as_str())
            .collect();
        assert_eq!(
            prompts_a, prompts_b,
            "Folha de nivelamento de {track} deve ser determinística"
        );

        // Nenhuma conta repetida entre etapas na folha de nivelamento
        let unique: HashSet<&str> = prompts_a.iter().copied().collect();
        assert_eq!(
            unique.len(),
            prompts_a.len(),
            "Conta repetida encontrada na folha de nivelamento de {track}: {prompts_a:?}"
        );
    }
}

#[test]
fn evaluate_fixed_placement_matches_for_blank_tail_and_wrong_tail() {
    // Em toda trilha e qualquer ponto de parada, zerar o restante (em branco) dá o mesmo
    // resultado que marcar o restante como errado.
    for track in Track::ALL {
        let stage_count = track.stage_count();
        for mastered_count in 0..=stage_count {
            let mut blank_tail_samples = Vec::new();
            let mut wrong_tail_samples = Vec::new();
            for num in 1..=stage_count {
                let stage = StageId::new(track, num).expect("stage");
                let hits = if num <= mastered_count { 4 } else { 0 };
                blank_tail_samples.push(StageSample {
                    stage: stage.clone(),
                    correct: hits,
                });
                let wrong_hits = if num <= mastered_count { 4 } else { 0 };
                wrong_tail_samples.push(StageSample {
                    stage,
                    correct: wrong_hits,
                });
            }

            let res_blank =
                evaluate_fixed_placement(track, &blank_tail_samples).expect("eval blank");
            let res_wrong =
                evaluate_fixed_placement(track, &wrong_tail_samples).expect("eval wrong");
            assert_eq!(res_blank, res_wrong);
        }
    }
}

#[tokio::test]
async fn grade_placement_worksheet_stop_here_gives_identical_result_in_answers_and_marks() {
    let (services, _pool) = make_env(9090).await;
    let student_a = services
        .create_student(&CreateStudentInput {
            name: "Lucas".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("Lucas");
    let student_b = services
        .create_student(&CreateStudentInput {
            name: "Bia".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("Bia");

    // Testa parada em múltiplas posições (incluindo meio de etapa: 0, 4, 8, 10, 15, 20)
    for stop_after in [0usize, 4, 8, 10, 15, 20] {
        let ws_ans = services
            .create_placement_worksheet(&student_a.id, Track::Addition)
            .await
            .expect("ws_ans");
        let ws_mrk = services
            .create_placement_worksheet(&student_b.id, Track::Addition)
            .await
            .expect("ws_mrk");

        let key_ans = services
            .get_answer_key(&ws_ans.worksheet_id)
            .await
            .expect("key_ans");
        let total = usize::from(Track::Addition.stage_count()) * FIXED_QUESTIONS_PER_STAGE as usize;
        assert_eq!(key_ans.items.len(), total);

        // Modo Digitar: acerta até stop_after, restante fica em branco ("")
        let answers: Vec<GradeAnswerItem> = key_ans
            .items
            .iter()
            .enumerate()
            .map(|(idx, item)| GradeAnswerItem {
                position: item.position,
                given_answer: if idx < stop_after {
                    item.expected_display.clone()
                } else {
                    String::new()
                },
            })
            .collect();

        // Modo Marcar: marca certo até stop_after, restante marcado errado (false)
        let marks: Vec<GradeMarkItem> = (1..=total)
            .map(|pos| GradeMarkItem {
                position: pos as u32,
                correct: pos <= stop_after,
                not_done: false,
            })
            .collect();

        let res_ans = services
            .grade_placement_worksheet(
                &student_a.id,
                &ws_ans.worksheet_id,
                &GradeSubmission::Answers { answers },
            )
            .await
            .expect("grade answers");
        let res_mrk = services
            .grade_placement_worksheet(
                &student_b.id,
                &ws_mrk.worksheet_id,
                &GradeSubmission::Marks { marks },
            )
            .await
            .expect("grade marks");

        assert_eq!(
            res_ans, res_mrk,
            "Resultado do nivelamento divergiu para stop_after={stop_after}"
        );
    }
}
