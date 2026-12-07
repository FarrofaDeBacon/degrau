use degrau_core::engine::{generate_block, StageId, Track};
use degrau_core::levels::{
    first_stage, goal_seconds, last_stage, next_stage, previous_stage, stage_info,
};
use degrau_core::progress::{
    evaluate_block, evaluate_fixed_placement, AdaptivePlacement, BlockInput, Outcome,
    ProgressState, StageSample,
};
use degrau_core::CoreError;

#[test]
fn all_30_stages_match_official_levels_table_and_navigation() {
    let expected: &[(&str, u8, bool, bool, u32, u32, u32)] = &[
        // (stage_id, index, is_first, is_last, initial, tightened, floor)
        ("addition.01", 1, true, false, 12, 10, 6),
        ("addition.02", 2, false, false, 12, 10, 6),
        ("addition.03", 3, false, false, 12, 10, 6),
        ("addition.04", 4, false, false, 12, 10, 6),
        ("addition.05", 5, false, false, 20, 16, 10),
        ("addition.06", 6, false, false, 20, 16, 10),
        ("addition.07", 7, false, false, 20, 16, 10),
        ("addition.08", 8, false, false, 20, 16, 10),
        ("addition.09", 9, false, true, 35, 28, 18),
        ("subtraction.01", 1, true, false, 12, 10, 6),
        ("subtraction.02", 2, false, false, 12, 10, 6),
        ("subtraction.03", 3, false, false, 12, 10, 6),
        ("subtraction.04", 4, false, false, 12, 10, 6),
        ("subtraction.05", 5, false, false, 20, 16, 10),
        ("subtraction.06", 6, false, false, 20, 16, 10),
        ("subtraction.07", 7, false, false, 20, 16, 10),
        ("subtraction.08", 8, false, false, 20, 16, 10),
        ("subtraction.09", 9, false, true, 35, 28, 18),
        ("multiplication.01", 1, true, false, 12, 10, 6),
        ("multiplication.02", 2, false, false, 12, 10, 6),
        ("multiplication.03", 3, false, false, 12, 10, 6),
        ("multiplication.04", 4, false, false, 12, 10, 6),
        ("multiplication.05", 5, false, false, 12, 10, 6),
        ("multiplication.06", 6, false, false, 20, 16, 10),
        ("multiplication.07", 7, false, true, 35, 28, 18),
        ("division.01", 1, true, false, 12, 10, 6),
        ("division.02", 2, false, false, 20, 16, 10),
        ("division.03", 3, false, false, 20, 16, 10),
        ("division.04", 4, false, false, 35, 28, 18),
        ("division.05", 5, false, true, 35, 28, 18),
        ("factors.01", 1, true, false, 12, 10, 6),
        ("factors.02", 2, false, false, 12, 10, 6),
        ("factors.03", 3, false, false, 12, 10, 6),
        ("factors.04", 4, false, false, 20, 16, 10),
        ("factors.05", 5, false, false, 12, 10, 6),
        ("factors.06", 6, false, false, 20, 16, 10),
        ("factors.07", 7, false, false, 35, 28, 18),
        ("factors.08", 8, false, true, 35, 28, 18),
        ("fractions.01", 1, true, false, 12, 10, 6),
        ("fractions.02", 2, false, false, 20, 16, 10),
        ("fractions.03", 3, false, false, 20, 16, 10),
        ("fractions.04", 4, false, false, 20, 16, 10),
        ("fractions.05", 5, false, false, 20, 16, 10),
        ("fractions.06", 6, false, false, 20, 16, 10),
        ("fractions.07", 7, false, false, 20, 16, 10),
        ("fractions.08", 8, false, false, 20, 16, 10),
        ("fractions.09", 9, false, false, 20, 16, 10),
        ("fractions.10", 10, false, false, 35, 28, 18),
        ("fractions.11", 11, false, false, 35, 28, 18),
        ("fractions.12", 12, false, false, 35, 28, 18),
        ("fractions.13", 13, false, false, 35, 28, 18),
        ("fractions.14", 14, false, false, 35, 28, 18),
        ("fractions.15", 15, false, false, 35, 28, 18),
        ("fractions.16", 16, false, true, 35, 28, 18),
        ("decimals.01", 1, true, false, 12, 10, 6),
        ("decimals.02", 2, false, false, 12, 10, 6),
        ("decimals.03", 3, false, false, 20, 16, 10),
        ("decimals.04", 4, false, false, 20, 16, 10),
        ("decimals.05", 5, false, false, 20, 16, 10),
        ("decimals.06", 6, false, false, 20, 16, 10),
        ("decimals.07", 7, false, false, 20, 16, 10),
        ("decimals.08", 8, false, false, 35, 28, 18),
        ("decimals.09", 9, false, false, 35, 28, 18),
        ("decimals.10", 10, false, false, 20, 16, 10),
        ("decimals.11", 11, false, false, 20, 16, 10),
        ("decimals.12", 12, false, false, 20, 16, 10),
        ("decimals.13", 13, false, false, 35, 28, 18),
        ("decimals.14", 14, false, false, 35, 28, 18),
        ("decimals.15", 15, false, false, 35, 28, 18),
        ("decimals.16", 16, false, true, 35, 28, 18),
        ("percent.01", 1, true, false, 12, 10, 6),
        ("percent.02", 2, false, false, 12, 10, 6),
        ("percent.03", 3, false, false, 20, 16, 10),
        ("percent.04", 4, false, false, 20, 16, 10),
        ("percent.05", 5, false, false, 12, 10, 6),
        ("percent.06", 6, false, false, 20, 16, 10),
        ("percent.07", 7, false, false, 20, 16, 10),
        ("percent.08", 8, false, false, 20, 16, 10),
        ("percent.09", 9, false, false, 35, 28, 18),
        ("percent.10", 10, false, false, 35, 28, 18),
        ("percent.11", 11, false, false, 35, 28, 18),
        ("percent.12", 12, false, false, 35, 28, 18),
        ("percent.13", 13, false, false, 35, 28, 18),
        ("percent.14", 14, false, false, 35, 28, 18),
        ("percent.15", 15, false, true, 35, 28, 18),
        ("powers.01", 1, true, false, 12, 10, 6),
        ("powers.02", 2, false, false, 12, 10, 6),
        ("powers.03", 3, false, false, 12, 10, 6),
        ("powers.04", 4, false, false, 12, 10, 6),
        ("powers.05", 5, false, false, 12, 10, 6),
        ("powers.06", 6, false, false, 20, 16, 10),
        ("powers.07", 7, false, false, 12, 10, 6),
        ("powers.08", 8, false, false, 12, 10, 6),
        ("powers.09", 9, false, false, 20, 16, 10),
        ("powers.10", 10, false, false, 35, 28, 18),
        ("powers.11", 11, false, false, 35, 28, 18),
        ("powers.12", 12, false, true, 35, 28, 18),
    ];

    assert_eq!(expected.len(), StageId::all().len());

    for &(id_str, index, is_first, is_last, initial, tightened, floor) in expected {
        let stage: StageId = id_str.parse().expect("valid stage id");
        let info = stage_info(&stage).expect("stage_info");

        assert_eq!(info.id, stage);
        assert_eq!(info.index, index);
        assert_eq!(info.is_first, is_first);
        assert_eq!(info.is_last, is_last);
        assert_eq!(info.initial_goal_seconds, initial);
        assert_eq!(info.floor_goal_seconds, floor);
        assert_eq!(goal_seconds(&stage, false).expect("normal goal"), initial);
        assert_eq!(
            goal_seconds(&stage, true).expect("tightened goal"),
            tightened
        );
        assert!(tightened >= floor);

        if is_first {
            assert_eq!(first_stage(stage.track), stage);
            assert_eq!(previous_stage(&stage), None);
        } else {
            let prev = previous_stage(&stage).expect("should have previous");
            assert_eq!(prev.track, stage.track);
            assert_eq!(prev.number, stage.number - 1);
        }

        if is_last {
            assert_eq!(last_stage(stage.track), stage);
            assert_eq!(next_stage(&stage), None);
        } else {
            let next = next_stage(&stage).expect("should have next");
            assert_eq!(next.track, stage.track);
            assert_eq!(next.number, stage.number + 1);
        }
    }

    // Etapa inválida retorna erro tipado / None sem panic
    let invalid = StageId {
        track: Track::Division,
        number: 99,
    };
    assert!(matches!(
        stage_info(&invalid),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        goal_seconds(&invalid, false),
        Err(CoreError::Validation(_))
    ));
    assert_eq!(next_stage(&invalid), None);
    assert_eq!(previous_stage(&invalid), None);
}

#[test]
fn accuracy_thresholds_table_for_n_20_10_and_15() {
    // Etapa intermediária (addition.03, meta 12s) para distinguir Regress de Repeat
    let state = ProgressState {
        track: Track::Addition,
        current_stage: StageId::new(Track::Addition, 3).expect("addition.03"),
        consecutive_approvals: 0,
        time_goal_tightened: false,
        placed_by_placement: false,
    };

    // (count, correct, expected_accuracy_floor, expected_outcome)
    let cases: &[(u32, u32, u32, Outcome)] = &[
        // n = 20
        (20, 20, 100, Outcome::Advance),
        (20, 18, 90, Outcome::Advance),
        (20, 17, 85, Outcome::Repeat),
        (20, 16, 80, Outcome::Repeat),
        (20, 15, 75, Outcome::Regress),
        (20, 0, 0, Outcome::Regress),
        // n = 10
        (10, 10, 100, Outcome::Advance),
        (10, 9, 90, Outcome::Advance),
        (10, 8, 80, Outcome::Repeat),
        (10, 7, 70, Outcome::Regress),
        // n = 15 (90% = 13.5 => 14 passa, 13 repete; 80% = 12 => 12 repete, 11 regride)
        (15, 15, 100, Outcome::Advance),
        (15, 14, 93, Outcome::Advance),
        (15, 13, 86, Outcome::Repeat),
        (15, 12, 80, Outcome::Repeat),
        (15, 11, 73, Outcome::Regress),
    ];

    for &(count, correct, expected_acc, expected_outcome) in cases {
        let eval = evaluate_block(
            &state,
            &BlockInput {
                question_count: count,
                correct_count: correct,
                total_seconds: 12 * count,
            },
        )
        .expect("evaluate_block");

        assert_eq!(
            eval.accuracy_percent, expected_acc,
            "accuracy para {correct}/{count}"
        );
        assert_eq!(
            eval.outcome, expected_outcome,
            "outcome para {correct}/{count}"
        );
    }
}

#[test]
fn time_goal_exact_boundaries_normal_and_tightened() {
    // Testa os três patamares de meta: 12/10, 20/16 e 35/28
    let stages: &[(Track, u8, u32, u32)] = &[
        (Track::Addition, 2, 12, 10),
        (Track::Subtraction, 6, 20, 16),
        (Track::Division, 5, 35, 28),
    ];

    for &(track, number, normal_goal, tightened_goal) in stages {
        let stage = StageId::new(track, number).expect("stage");

        for (tightened, expected_goal) in [(false, normal_goal), (true, tightened_goal)] {
            let state = ProgressState {
                track,
                current_stage: stage.clone(),
                consecutive_approvals: if tightened { 3 } else { 0 },
                time_goal_tightened: tightened,
                placed_by_placement: false,
            };

            let exact_limit = expected_goal * 20;
            let on_time = evaluate_block(
                &state,
                &BlockInput {
                    question_count: 20,
                    correct_count: 18,
                    total_seconds: exact_limit,
                },
            )
            .expect("on_time");
            assert_eq!(on_time.goal_seconds, expected_goal);
            assert_eq!(
                on_time.avg_millis_per_question,
                u64::from(expected_goal) * 1000
            );
            assert_eq!(on_time.outcome, Outcome::Advance);

            let over_by_one = evaluate_block(
                &state,
                &BlockInput {
                    question_count: 20,
                    correct_count: 20,
                    total_seconds: exact_limit + 1,
                },
            )
            .expect("over_by_one");
            assert_eq!(over_by_one.goal_seconds, expected_goal);
            assert_eq!(over_by_one.outcome, Outcome::Repeat);
            assert_eq!(over_by_one.new_state.consecutive_approvals, 0);
            assert_eq!(over_by_one.new_state.time_goal_tightened, tightened);
        }
    }
}

#[test]
fn state_transitions_tightening_repeat_regress_first_and_last_stage() {
    let mut state = ProgressState::initial(Track::Division);
    assert_eq!(
        state.current_stage,
        StageId::new(Track::Division, 1).expect("div.01")
    );
    assert_eq!(state.consecutive_approvals, 0);
    assert!(!state.time_goal_tightened);

    // 1) Abaixo de 80% na etapa 01 => Repeat (não Regress), permanece na etapa 01
    let r_first = evaluate_block(
        &state,
        &BlockInput {
            question_count: 20,
            correct_count: 10,
            total_seconds: 200,
        },
    )
    .expect("regress on first");
    assert_eq!(r_first.outcome, Outcome::Repeat);
    assert_eq!(
        r_first.next_stage,
        StageId::new(Track::Division, 1).expect("div.01")
    );
    assert!(!r_first.track_completed);
    state = r_first.new_state;

    // 2) 3 avanços seguidos: div.01 (12s) -> div.02 (20s) -> div.03 (20s) -> div.04 (35s)
    let a1 = evaluate_block(
        &state,
        &BlockInput {
            question_count: 20,
            correct_count: 18,
            total_seconds: 12 * 20,
        },
    )
    .expect("advance 1");
    assert_eq!(a1.outcome, Outcome::Advance);
    assert_eq!(a1.goal_seconds, 12);
    assert_eq!(a1.new_state.consecutive_approvals, 1);
    assert!(!a1.new_state.time_goal_tightened);
    state = a1.new_state;

    let a2 = evaluate_block(
        &state,
        &BlockInput {
            question_count: 20,
            correct_count: 19,
            total_seconds: 20 * 20,
        },
    )
    .expect("advance 2");
    assert_eq!(a2.outcome, Outcome::Advance);
    assert_eq!(a2.goal_seconds, 20);
    assert_eq!(a2.new_state.consecutive_approvals, 2);
    assert!(!a2.new_state.time_goal_tightened);
    state = a2.new_state;

    // No 3º avanço, a avaliação ainda usa a meta normal (20s) ANTES da transição,
    // e a transição liga time_goal_tightened = true.
    let a3 = evaluate_block(
        &state,
        &BlockInput {
            question_count: 20,
            correct_count: 20,
            total_seconds: 20 * 20,
        },
    )
    .expect("advance 3");
    assert_eq!(a3.outcome, Outcome::Advance);
    assert_eq!(a3.goal_seconds, 20);
    assert_eq!(
        a3.new_state.current_stage,
        StageId::new(Track::Division, 4).expect("div.04")
    );
    assert_eq!(a3.new_state.consecutive_approvals, 3);
    assert!(a3.new_state.time_goal_tightened);
    state = a3.new_state;

    // 3) Em div.04 com tightened = true, a meta é 28s (não 35s): 28*20 + 1 => Repeat,
    //    zerando consecutive_approvals mas mantendo time_goal_tightened = true.
    let rep = evaluate_block(
        &state,
        &BlockInput {
            question_count: 20,
            correct_count: 20,
            total_seconds: 28 * 20 + 1,
        },
    )
    .expect("repeat on tightened");
    assert_eq!(rep.outcome, Outcome::Repeat);
    assert_eq!(rep.goal_seconds, 28);
    assert_eq!(rep.new_state.consecutive_approvals, 0);
    assert!(rep.new_state.time_goal_tightened);
    state = rep.new_state;

    // 4) Regress em div.04 => volta para div.03, zera consecutive_approvals e DESLIGA tightened
    let reg = evaluate_block(
        &state,
        &BlockInput {
            question_count: 20,
            correct_count: 15,
            total_seconds: 300,
        },
    )
    .expect("regress");
    assert_eq!(reg.outcome, Outcome::Regress);
    assert_eq!(
        reg.next_stage,
        StageId::new(Track::Division, 3).expect("div.03")
    );
    assert_eq!(reg.new_state.consecutive_approvals, 0);
    assert!(!reg.new_state.time_goal_tightened);

    // 5) Advance na última etapa (division.05): mantém etapa e marca track_completed = true
    let last_state = ProgressState {
        track: Track::Division,
        current_stage: StageId::new(Track::Division, 5).expect("div.05"),
        consecutive_approvals: 2,
        time_goal_tightened: false,
        placed_by_placement: false,
    };
    let done = evaluate_block(
        &last_state,
        &BlockInput {
            question_count: 20,
            correct_count: 18,
            total_seconds: 35 * 20,
        },
    )
    .expect("advance on last stage");
    assert_eq!(done.outcome, Outcome::Advance);
    assert!(done.track_completed);
    assert_eq!(
        done.next_stage,
        StageId::new(Track::Division, 5).expect("div.05")
    );
    assert_eq!(done.new_state.current_stage, done.next_stage);
    assert_eq!(done.new_state.consecutive_approvals, 3);
    assert!(done.new_state.time_goal_tightened);
}

/// Implementação de referência independente para cruzar na varredura exaustiva.
fn reference_outcome(
    correct: u32,
    count: u32,
    total_seconds: u32,
    goal_seconds: u32,
    is_first: bool,
) -> Outcome {
    let pct_x100 = u64::from(correct) * 100;
    let limit_90 = 90 * u64::from(count);
    let limit_80 = 80 * u64::from(count);
    let within_time = u64::from(total_seconds) <= u64::from(goal_seconds) * u64::from(count);

    let accuracy_tier = if pct_x100 >= limit_90 {
        90
    } else if pct_x100 >= limit_80 {
        80
    } else {
        0
    };

    match (accuracy_tier, within_time, is_first) {
        (90, true, _) => Outcome::Advance,
        (90, false, _) | (80, _, _) | (0, _, true) => Outcome::Repeat,
        (0, _, false) => Outcome::Regress,
        _ => unreachable!(),
    }
}

#[test]
fn exhaustive_sweep_matches_independent_reference_implementation() {
    let test_stages = [
        (Track::Addition, 1_u8, true),
        (Track::Addition, 5, false),
        (Track::Addition, 9, false),
    ];

    for (track, number, is_first) in test_stages {
        let stage = StageId::new(track, number).expect("stage");
        for tightened in [false, true] {
            let goal = goal_seconds(&stage, tightened).expect("goal");
            let state = ProgressState {
                track,
                current_stage: stage.clone(),
                consecutive_approvals: if tightened { 3 } else { 0 },
                time_goal_tightened: tightened,
                placed_by_placement: false,
            };

            let sample_times = [
                0,
                1,
                goal * 10,
                goal * 20 - 1,
                goal * 20,
                goal * 20 + 1,
                goal * 40,
            ];

            for correct in 0..=20_u32 {
                for &total_seconds in &sample_times {
                    let eval = evaluate_block(
                        &state,
                        &BlockInput {
                            question_count: 20,
                            correct_count: correct,
                            total_seconds,
                        },
                    )
                    .expect("evaluate_block");

                    let expected = reference_outcome(correct, 20, total_seconds, goal, is_first);
                    assert_eq!(
                        eval.outcome, expected,
                        "Divergência em {stage} (tightened={tightened}) correct={correct}/20 time={total_seconds}s"
                    );
                }
            }
        }
    }
}

#[test]
fn adaptive_placement_scenarios_and_generate_block_integration() {
    // 1) Perfeito até etapa 3 (5+5+5) e 2 erros seguidos na etapa 4 => last_mastered = 3, placed = 2
    let mut p = AdaptivePlacement::new(Track::Addition);
    assert_eq!(
        p.current_stage(),
        &StageId::new(Track::Addition, 1).expect("add.01")
    );
    assert!(!p.is_finished());
    assert_eq!(p.result(), None);

    for expected_stage in 1..=3_u8 {
        assert_eq!(
            p.current_stage(),
            &StageId::new(Track::Addition, expected_stage).expect("stage")
        );
        // Prova que o fornecimento das questões integra diretamente com engine::generate_block
        let block = generate_block(p.current_stage(), u64::from(expected_stage), 5).expect("block");
        assert_eq!(block.len(), 5);
        for _ in 0..5 {
            p.record_answer(true).expect("record true");
        }
    }
    assert_eq!(
        p.current_stage(),
        &StageId::new(Track::Addition, 4).expect("add.04")
    );
    p.record_answer(false).expect("err 1");
    assert!(!p.is_finished());
    p.record_answer(false).expect("err 2");
    assert!(p.is_finished());

    let res = p.result().expect("placement result");
    assert_eq!(res.track, Track::Addition);
    assert_eq!(
        res.last_mastered,
        Some(StageId::new(Track::Addition, 3).expect("add.03"))
    );
    assert_eq!(
        res.placed_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    assert_eq!(res.questions_asked, 17);

    // Chamar record_answer após finalizado retorna erro sem panic
    assert!(matches!(
        p.record_answer(true),
        Err(CoreError::Validation(_))
    ));

    let state = ProgressState::from_placement(&res);
    assert_eq!(state.current_stage, res.placed_stage);
    assert!(state.placed_by_placement);
    assert_eq!(state.consecutive_approvals, 0);
    assert!(!state.time_goal_tightened);

    // 2) Falha logo na etapa 01 => last_mastered = None, placed = 01
    let mut p_fail_1 = AdaptivePlacement::new(Track::Subtraction);
    p_fail_1.record_answer(false).expect("err 1");
    p_fail_1.record_answer(false).expect("err 2");
    let res_fail_1 = p_fail_1.result().expect("res fail 1");
    assert_eq!(res_fail_1.last_mastered, None);
    assert_eq!(
        res_fail_1.placed_stage,
        StageId::new(Track::Subtraction, 1).expect("sub.01")
    );
    assert_eq!(res_fail_1.questions_asked, 2);

    // 3) Alternando certo/errado => encerra no teto de 15 perguntas
    let mut p_cap = AdaptivePlacement::new(Track::Multiplication);
    for i in 0..15 {
        assert!(!p_cap.is_finished());
        p_cap.record_answer(i % 2 == 0).expect("alternating");
    }
    assert!(p_cap.is_finished());
    let res_cap = p_cap.result().expect("res cap");
    assert_eq!(res_cap.last_mastered, None);
    assert_eq!(
        res_cap.placed_stage,
        StageId::new(Track::Multiplication, 1).expect("mul.01")
    );
    assert_eq!(res_cap.questions_asked, 15);

    // 4) Dominar na 15ª pergunta exata (10 alternadas + 5 acertos) sobe de etapa sem encerrar
    let mut p_edge15 = AdaptivePlacement::new(Track::Division);
    for i in 0..10 {
        p_edge15.record_answer(i % 2 == 0).expect("alternating 10");
    }
    for _ in 0..5 {
        p_edge15.record_answer(true).expect("streak 5 on q15");
    }
    assert!(!p_edge15.is_finished());
    assert_eq!(
        p_edge15.current_stage(),
        &StageId::new(Track::Division, 2).expect("div.02")
    );

    // 5) Dominar toda a trilha => encerra com last_mastered = última etapa, placed = penúltima
    let mut p_all = AdaptivePlacement::new(Track::Division);
    for _ in 0..(5 * 5) {
        assert!(!p_all.is_finished());
        p_all.record_answer(true).expect("perfect");
    }
    assert!(p_all.is_finished());
    let res_all = p_all.result().expect("res all");
    assert_eq!(
        res_all.last_mastered,
        Some(StageId::new(Track::Division, 5).expect("div.05"))
    );
    assert_eq!(
        res_all.placed_stage,
        StageId::new(Track::Division, 4).expect("div.04")
    );
    assert_eq!(res_all.questions_asked, 25);
}

#[test]
fn fixed_placement_scenarios_and_validation_errors() {
    let make_samples = |track: Track, scores: &[u32]| -> Vec<StageSample> {
        scores
            .iter()
            .enumerate()
            .map(|(i, &correct)| StageSample {
                stage: StageId::new(track, (i + 1) as u8).expect("stage"),
                correct,
            })
            .collect()
    };

    // 1) Perfeito até 3, falha na 4 (correct <= 2) => last_mastered = 3, placed = 2
    let r1 = evaluate_fixed_placement(
        Track::Addition,
        &make_samples(Track::Addition, &[4, 4, 3, 2, 4]),
    )
    .expect("fixed 1");
    assert_eq!(
        r1.last_mastered,
        Some(StageId::new(Track::Addition, 3).expect("add.03"))
    );
    assert_eq!(
        r1.placed_stage,
        StageId::new(Track::Addition, 2).expect("add.02")
    );
    assert_eq!(r1.questions_asked, 20);

    // 2) Falha logo na 01 => last_mastered = None, placed = 01
    let r2 = evaluate_fixed_placement(
        Track::Subtraction,
        &make_samples(Track::Subtraction, &[2, 4, 4]),
    )
    .expect("fixed 2");
    assert_eq!(r2.last_mastered, None);
    assert_eq!(
        r2.placed_stage,
        StageId::new(Track::Subtraction, 1).expect("sub.01")
    );

    // 3) Domina apenas 01, falha na 02 => last_mastered = 01, placed = 01
    let r3 = evaluate_fixed_placement(
        Track::Multiplication,
        &make_samples(Track::Multiplication, &[3, 1]),
    )
    .expect("fixed 3");
    assert_eq!(
        r3.last_mastered,
        Some(StageId::new(Track::Multiplication, 1).expect("mul.01"))
    );
    assert_eq!(
        r3.placed_stage,
        StageId::new(Track::Multiplication, 1).expect("mul.01")
    );

    // 4) Todas >= 3 até a última etapa => last_mastered = última, placed = penúltima
    let r4 = evaluate_fixed_placement(
        Track::Division,
        &make_samples(Track::Division, &[4, 3, 4, 3, 4]),
    )
    .expect("fixed 4");
    assert_eq!(
        r4.last_mastered,
        Some(StageId::new(Track::Division, 5).expect("div.05"))
    );
    assert_eq!(
        r4.placed_stage,
        StageId::new(Track::Division, 4).expect("div.04")
    );
    assert_eq!(r4.questions_asked, 20);

    // 5) Erros de entrada retornam CoreError::Validation sem panic
    assert!(matches!(
        evaluate_fixed_placement(Track::Addition, &[]),
        Err(CoreError::Validation(_))
    ));
    // Fora de ordem (começando na 02)
    assert!(matches!(
        evaluate_fixed_placement(
            Track::Addition,
            &[StageSample {
                stage: StageId::new(Track::Addition, 2).expect("add.02"),
                correct: 4,
            }]
        ),
        Err(CoreError::Validation(_))
    ));
    // Buraco na sequência (01, 03)
    assert!(matches!(
        evaluate_fixed_placement(
            Track::Addition,
            &[
                StageSample {
                    stage: StageId::new(Track::Addition, 1).expect("add.01"),
                    correct: 4,
                },
                StageSample {
                    stage: StageId::new(Track::Addition, 3).expect("add.03"),
                    correct: 4,
                },
            ]
        ),
        Err(CoreError::Validation(_))
    ));
    // Trilha divergente
    assert!(matches!(
        evaluate_fixed_placement(
            Track::Addition,
            &[StageSample {
                stage: StageId::new(Track::Subtraction, 1).expect("sub.01"),
                correct: 4,
            }]
        ),
        Err(CoreError::Validation(_))
    ));
    // correct > 4
    assert!(matches!(
        evaluate_fixed_placement(
            Track::Addition,
            &[StageSample {
                stage: StageId::new(Track::Addition, 1).expect("add.01"),
                correct: 5,
            }]
        ),
        Err(CoreError::Validation(_))
    ));
}

#[test]
fn evaluate_block_rejects_invalid_inputs_without_panic() {
    let valid_state = ProgressState::initial(Track::Addition);

    // question_count = 0
    assert!(matches!(
        evaluate_block(
            &valid_state,
            &BlockInput {
                question_count: 0,
                correct_count: 0,
                total_seconds: 0,
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // correct_count > question_count
    assert!(matches!(
        evaluate_block(
            &valid_state,
            &BlockInput {
                question_count: 20,
                correct_count: 21,
                total_seconds: 100,
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // Trilha inconsistente no estado
    let mismatched_state = ProgressState {
        track: Track::Addition,
        current_stage: StageId::new(Track::Subtraction, 1).expect("sub.01"),
        consecutive_approvals: 0,
        time_goal_tightened: false,
        placed_by_placement: false,
    };
    assert!(matches!(
        evaluate_block(
            &mismatched_state,
            &BlockInput {
                question_count: 20,
                correct_count: 20,
                total_seconds: 100,
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // Etapa inexistente no estado
    let invalid_stage_state = ProgressState {
        track: Track::Addition,
        current_stage: StageId {
            track: Track::Addition,
            number: 99,
        },
        consecutive_approvals: 0,
        time_goal_tightened: false,
        placed_by_placement: false,
    };
    assert!(matches!(
        evaluate_block(
            &invalid_stage_state,
            &BlockInput {
                question_count: 20,
                correct_count: 20,
                total_seconds: 100,
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // Extremo u32::MAX em total_seconds não causa overflow nem panic
    let extreme = evaluate_block(
        &valid_state,
        &BlockInput {
            question_count: 20,
            correct_count: 20,
            total_seconds: u32::MAX,
        },
    )
    .expect("no overflow on u32::MAX");
    assert_eq!(extreme.outcome, Outcome::Repeat);
}
