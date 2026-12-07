use degrau_core::{
    canonical, canonical_decimal, check_answer, check_answer_detailed, generate_block,
    goal_seconds, stage_info, track_catalog, Answer, AnswerVerdict, IncorrectReason, Prerequisite,
    Question, QuestionLayout, StageId, Track, ENGINE_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const BLOCK_SIZE: usize = 20;
const GOLDEN_V5_SEED: u64 = 2026_1212;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct GoldenSnapshot {
    engine_version: u32,
    seed: u64,
    block_size: usize,
    stages: BTreeMap<String, Vec<Question>>,
}

fn gcd_ref(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn parse_positive_int(s: &str) -> i64 {
    assert!(
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()),
        "Inteiro inválido: '{s}'"
    );
    let v: i64 = s.parse().expect("parse i64");
    assert!(v > 0, "Esperado inteiro positivo, recebido '{s}'");
    v
}

/// Implementação independente de parse decimal canônico (ex.: "0,35", "0,05", "0,5") -> (units, scale).
fn parse_canonical_decimal_prompt(s: &str) -> (i64, u8) {
    let (int_part, frac_part) = s
        .split_once(',')
        .unwrap_or_else(|| panic!("Decimal no prompt deveria conter vírgula: '{s}'"));
    assert!(
        !int_part.is_empty() && int_part.bytes().all(|b| b.is_ascii_digit()),
        "Parte inteira inválida em '{s}'"
    );
    assert!(
        !frac_part.is_empty() && frac_part.bytes().all(|b| b.is_ascii_digit()),
        "Parte fracionária inválida em '{s}'"
    );
    assert!(
        !frac_part.ends_with('0'),
        "Decimal no prompt não pode ter zero à direita: '{s}'"
    );
    let scale = u8::try_from(frac_part.len()).expect("scale");
    let int_v: i64 = int_part.parse().expect("int");
    let frac_v: i64 = frac_part.parse().expect("frac");
    let units = int_v * 10_i64.pow(u32::from(scale)) + frac_v;
    (units, scale)
}

fn assert_answer_positive_and_canonical(ans: &Answer, ctx: &str) {
    match ans {
        Answer::Integer(v) => assert!(*v > 0, "Inteiro deve ser positivo em {ctx}: {v}"),
        Answer::Decimal { units, scale } => {
            assert!(*units > 0, "Decimal deve ser positivo em {ctx}");
            assert!(*scale >= 1, "Decimal canônico deve ter scale >= 1 em {ctx}");
            assert_ne!(
                *units % 10,
                0,
                "Decimal canônico não pode ter zero à direita em {ctx}: ({units}, {scale})"
            );
        }
        Answer::Fraction {
            numerator,
            denominator,
        } => {
            assert!(
                *numerator > 0 && *denominator >= 2,
                "Fração inválida em {ctx}"
            );
            assert!(
                *numerator < *denominator,
                "Fração deve ser própria em {ctx}"
            );
            assert_eq!(
                gcd_ref(*numerator, *denominator),
                1,
                "Fração deve ser irredutível em {ctx}: {numerator}/{denominator}"
            );
        }
        other => panic!("Formato de resposta inesperado na trilha percent em {ctx}: {other:?}"),
    }
}

#[test]
fn percent_catalog_prerequisites_and_time_goals_match_spec() {
    const {
        assert!(ENGINE_VERSION >= 5);
    }

    let catalog = track_catalog();
    assert_eq!(catalog.len(), 9);
    let pct = catalog
        .iter()
        .find(|info| info.track == Track::Percent)
        .expect("trilha percent no catálogo");
    assert_eq!(pct.stage_count, 15);
    assert_eq!(
        pct.prerequisites,
        vec![
            Prerequisite {
                track: Track::Decimals,
                min_stage_index: 3,
            },
            Prerequisite {
                track: Track::Fractions,
                min_stage_index: 3,
            },
            Prerequisite {
                track: Track::Multiplication,
                min_stage_index: 6,
            },
            Prerequisite {
                track: Track::Division,
                min_stage_index: 3,
            },
        ]
    );

    let expected_goals: [(u8, u32); 15] = [
        (1, 12),
        (2, 12),
        (3, 20),
        (4, 20),
        (5, 12),
        (6, 20),
        (7, 20),
        (8, 20),
        (9, 35),
        (10, 35),
        (11, 35),
        (12, 35),
        (13, 35),
        (14, 35),
        (15, 35),
    ];

    for (num, expected_initial) in expected_goals {
        let stage = StageId::new(Track::Percent, num).expect("stage");
        let info = stage_info(&stage).expect("stage_info");
        assert_eq!(
            info.initial_goal_seconds, expected_initial,
            "Meta inicial incorreta em {stage}"
        );
        assert_eq!(goal_seconds(&stage, false).expect("goal"), expected_initial);
        assert_eq!(info.floor_goal_seconds, expected_initial.div_ceil(2));
        let expected_tight = ((expected_initial * 8 + 5) / 10).max(info.floor_goal_seconds);
        assert_eq!(goal_seconds(&stage, true).expect("tight"), expected_tight);
    }
}

#[test]
fn check_answer_covers_all_percent_formats_and_invalid_inputs_without_panic() {
    // 01: porcentagem -> decimal (35% = 0,35)
    let q01 = Question {
        stage_id: StageId::new(Track::Percent, 1).expect("s"),
        prompt: "35%".to_string(),
        answer: canonical_decimal(35, 2).expect("0,35"),
        error_tags: vec!["percent_convert".to_string()],
        layout: QuestionLayout::Equation,
    };
    for ok_in in ["0,35", "0.35", ",35", ".35", "0,350", "00,35", " 0,35 "] {
        assert_eq!(
            check_answer_detailed(&q01, ok_in),
            AnswerVerdict::Correct,
            "percent.01 deveria aceitar '{ok_in}'"
        );
        assert!(check_answer(&q01, ok_in));
    }
    for bad_in in ["", "35", "35%", "35/100", "0,35,", "0,3,5", "-0,35", "abc"] {
        assert_eq!(
            check_answer_detailed(&q01, bad_in),
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
            "percent.01 deveria rejeitar '{bad_in}'"
        );
    }

    // 03: porcentagem -> fração irredutível (25% = 1/4; 25/100 => NotSimplified)
    let q03 = Question {
        stage_id: StageId::new(Track::Percent, 3).expect("s"),
        prompt: "25%".to_string(),
        answer: canonical(25, 100).expect("1/4"),
        error_tags: vec!["percent_convert".to_string()],
        layout: QuestionLayout::Equation,
    };
    assert_eq!(check_answer_detailed(&q03, "1/4"), AnswerVerdict::Correct);
    assert_eq!(
        check_answer_detailed(&q03, " 1 / 4 "),
        AnswerVerdict::Correct
    );
    for ns_in in ["25/100", "2/8", "5/20"] {
        assert_eq!(
            check_answer_detailed(&q03, ns_in),
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
            "percent.03 deveria retornar NotSimplified para '{ns_in}'"
        );
        assert!(!check_answer(&q03, ns_in));
    }
    for bad_in in ["", "0,25", "25%", "1/0", "1//4", "-1/4", "abc", "1/2/3"] {
        assert_eq!(
            check_answer_detailed(&q03, bad_in),
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
            "percent.03 deveria rejeitar '{bad_in}'"
        );
    }

    // 02, 04, 11, 15: respostas inteiras com layout blank
    for (stage_num, prompt, expected_int) in [
        (2_u8, "0,35 = __%", 35_i64),
        (4, "1/4 = __%", 25),
        (11, "20/80 = __%", 25),
        (15, "25% × __ = 20", 80),
    ] {
        let q = Question {
            stage_id: StageId::new(Track::Percent, stage_num).expect("s"),
            prompt: prompt.to_string(),
            answer: Answer::Integer(expected_int),
            error_tags: vec!["percent_convert".to_string()],
            layout: QuestionLayout::Blank,
        };
        assert_eq!(
            check_answer_detailed(&q, &expected_int.to_string()),
            AnswerVerdict::Correct
        );
        assert_eq!(
            check_answer_detailed(&q, &format!("  {expected_int}  ")),
            AnswerVerdict::Correct
        );
        for bad_in in [
            "",
            &format!("{expected_int}%"),
            &format!("{expected_int},5"),
            &format!("-{expected_int}"),
            "abc",
            "0",
        ] {
            assert_eq!(
                check_answer_detailed(&q, bad_in),
                AnswerVerdict::Incorrect(IncorrectReason::Wrong),
                "percent.{stage_num:02} deveria rejeitar '{bad_in}'"
            );
        }
    }

    // 10: decimal de 1 casa (35% × 50 = 17,5)
    let q10 = Question {
        stage_id: StageId::new(Track::Percent, 10).expect("s"),
        prompt: "35% × 50".to_string(),
        answer: canonical_decimal(175, 1).expect("17,5"),
        error_tags: vec!["percent_of".to_string()],
        layout: QuestionLayout::Equation,
    };
    for ok_in in ["17,5", "17.5", "17,50", "017,5"] {
        assert_eq!(check_answer_detailed(&q10, ok_in), AnswerVerdict::Correct);
    }
    for bad_in in ["", "17", "17,5%", "175/10", "17,", "abc", "1234567890"] {
        assert_eq!(
            check_answer_detailed(&q10, bad_in),
            AnswerVerdict::Incorrect(IncorrectReason::Wrong)
        );
    }

    // 14: acréscimo/desconto podendo ser inteiro canônico ou decimal canônico
    let q14_dec = Question {
        stage_id: StageId::new(Track::Percent, 14).expect("s"),
        prompt: "50 + 15%".to_string(),
        answer: canonical_decimal(575, 1).expect("57,5"),
        error_tags: vec!["percent_change".to_string()],
        layout: QuestionLayout::Equation,
    };
    assert_eq!(
        check_answer_detailed(&q14_dec, "57,5"),
        AnswerVerdict::Correct
    );
    assert_eq!(
        check_answer_detailed(&q14_dec, "57.5"),
        AnswerVerdict::Correct
    );
    assert_eq!(
        check_answer_detailed(&q14_dec, "57,5%"),
        AnswerVerdict::Incorrect(IncorrectReason::Wrong)
    );

    let q14_int = Question {
        stage_id: StageId::new(Track::Percent, 14).expect("s"),
        prompt: "100 + 15%".to_string(),
        answer: Answer::Integer(115),
        error_tags: vec!["percent_change".to_string()],
        layout: QuestionLayout::Equation,
    };
    for ok_in in ["115", "115,0", "115.00"] {
        assert_eq!(
            check_answer_detailed(&q14_int, ok_in),
            AnswerVerdict::Correct
        );
    }
    assert_eq!(
        check_answer_detailed(&q14_int, "115/1"),
        AnswerVerdict::Incorrect(IncorrectReason::Wrong)
    );
}

#[test]
fn all_15_percent_stages_independently_validated_across_1000_seeds() {
    let mut saw_gcd_gt_1_in_11 = false;
    let mut saw_gcd_eq_1_in_11 = false;
    let mut saw_add_in_14 = false;
    let mut saw_sub_in_14 = false;
    let mut saw_int_in_14 = false;
    let mut saw_dec_in_14 = false;

    for stage_num in 1..=15_u8 {
        let stage = StageId::new(Track::Percent, stage_num).expect("stage");

        for seed in 0..1000_u64 {
            let block = generate_block(&stage, seed, BLOCK_SIZE)
                .unwrap_or_else(|e| panic!("Falha em {stage} seed {seed}: {e}"));
            assert_eq!(block.len(), BLOCK_SIZE);

            // Unicidade: sem repetição quando espaço >= 20; em percent.03 (espaço 12), rodada 1 única e sem consecutivas
            if stage_num == 3 {
                let first_12: HashSet<&str> =
                    block[..12].iter().map(|q| q.prompt.as_str()).collect();
                assert_eq!(
                    first_12.len(),
                    12,
                    "percent.03 deve cobrir os 12 valores únicos antes de repetir (seed {seed})"
                );
                for pair in block.windows(2) {
                    assert_ne!(
                        pair[0].prompt, pair[1].prompt,
                        "percent.03 não pode repetir consecutivas (seed {seed})"
                    );
                }
            } else {
                let unique: HashSet<&str> = block.iter().map(|q| q.prompt.as_str()).collect();
                assert_eq!(
                    unique.len(),
                    BLOCK_SIZE,
                    "Repetição indevida em {stage} seed {seed}"
                );
            }

            for q in &block {
                let ctx = format!("{stage} seed {seed} prompt='{}'", q.prompt);
                assert_eq!(q.stage_id, stage);
                assert!(
                    !q.prompt.contains(" de ") && !q.prompt.contains("DE"),
                    "Prompt deve ser 100% simbólico sem 'de': {ctx}"
                );
                assert_answer_positive_and_canonical(&q.answer, &ctx);
                assert!(
                    check_answer(q, &q.answer.to_string()),
                    "check_answer deve aceitar expected_display em {ctx}"
                );

                match stage_num {
                    1 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_convert"]);
                        let p_str = q.prompt.strip_suffix('%').expect("termina com %");
                        let p = parse_positive_int(p_str);
                        assert!((1..=99).contains(&p), "p fora de 1..=99: {ctx}");
                        let expected = canonical_decimal(p, 2).expect("canonical");
                        assert!(matches!(expected, Answer::Decimal { .. }));
                        assert_eq!(q.answer, expected, "Resposta divergente em {ctx}");
                    }
                    2 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["percent_convert"]);
                        let d_str = q.prompt.strip_suffix(" = __%").expect("sufixo = __%");
                        let (units, scale) = parse_canonical_decimal_prompt(d_str);
                        assert!(scale == 1 || scale == 2, "scale deve ser 1 ou 2: {ctx}");
                        let p = if scale == 1 { units * 10 } else { units };
                        assert!((1..=99).contains(&p), "p fora de 1..=99: {ctx}");
                        assert_eq!(q.answer, Answer::Integer(p), "Resposta divergente em {ctx}");
                    }
                    3 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_convert"]);
                        let p_str = q.prompt.strip_suffix('%').expect("termina com %");
                        let p = parse_positive_int(p_str);
                        assert!(
                            [5, 10, 15, 20, 25, 30, 40, 50, 60, 75, 80, 90].contains(&p),
                            "p fora do conjunto em {ctx}"
                        );
                        let expected = canonical(p, 100).expect("canonical frac");
                        assert!(matches!(expected, Answer::Fraction { .. }));
                        assert_eq!(q.answer, expected, "Resposta divergente em {ctx}");
                    }
                    4 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["percent_convert"]);
                        let frac_str = q.prompt.strip_suffix(" = __%").expect("sufixo = __%");
                        let (n_str, d_str) = frac_str.split_once('/').expect("fração n/d");
                        let num = parse_positive_int(n_str);
                        let den = parse_positive_int(d_str);
                        assert!([2, 4, 5, 10, 20, 25, 50].contains(&den), "d fora: {ctx}");
                        assert!(num >= 1 && num < den, "n fora de 1..d: {ctx}");
                        assert_eq!(gcd_ref(num, den), 1, "fração deve ser irredutível: {ctx}");
                        assert_eq!((100 * num) % den, 0);
                        assert_eq!(
                            q.answer,
                            Answer::Integer((100 * num) / den),
                            "Resposta divergente em {ctx}"
                        );
                    }
                    5 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_of"]);
                        let (left, right) = q.prompt.split_once(" × ").expect("p% × n");
                        let p = parse_positive_int(left.strip_suffix('%').expect("%"));
                        let val = parse_positive_int(right);
                        assert!([10, 50].contains(&p), "p inválido em {ctx}");
                        assert!(
                            (10..=500).contains(&val) && val % 10 == 0,
                            "n inválido em {ctx}"
                        );
                        assert_eq!((val * p) % 100, 0);
                        assert_eq!(q.answer, Answer::Integer((val * p) / 100));
                    }
                    6 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_of"]);
                        let (left, right) = q.prompt.split_once(" × ").expect("p% × n");
                        let p = parse_positive_int(left.strip_suffix('%').expect("%"));
                        let val = parse_positive_int(right);
                        assert!([25, 75].contains(&p), "p inválido em {ctx}");
                        assert!(
                            (4..=400).contains(&val) && val % 4 == 0,
                            "n inválido em {ctx}"
                        );
                        assert_eq!((val * p) % 100, 0);
                        assert_eq!(q.answer, Answer::Integer((val * p) / 100));
                    }
                    7 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_of"]);
                        let (left, right) = q.prompt.split_once(" × ").expect("p% × n");
                        let p = parse_positive_int(left.strip_suffix('%').expect("%"));
                        let val = parse_positive_int(right);
                        assert!(
                            [20, 30, 40, 60, 70, 80, 90].contains(&p),
                            "p inválido em {ctx}"
                        );
                        assert!(
                            (10..=500).contains(&val) && val % 10 == 0,
                            "n inválido em {ctx}"
                        );
                        assert_eq!((val * p) % 100, 0);
                        assert_eq!(q.answer, Answer::Integer((val * p) / 100));
                    }
                    8 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_of"]);
                        let (left, right) = q.prompt.split_once(" × ").expect("p% × n");
                        let p = parse_positive_int(left.strip_suffix('%').expect("%"));
                        let val = parse_positive_int(right);
                        assert!(
                            [5, 15, 35, 45, 65, 85, 95].contains(&p),
                            "p inválido em {ctx}"
                        );
                        assert!(
                            (20..=400).contains(&val) && val % 20 == 0,
                            "n inválido em {ctx}"
                        );
                        assert_eq!((val * p) % 100, 0);
                        assert_eq!(q.answer, Answer::Integer((val * p) / 100));
                    }
                    9 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_of"]);
                        let (left, right) = q.prompt.split_once(" × ").expect("p% × n");
                        let p = parse_positive_int(left.strip_suffix('%').expect("%"));
                        let val = parse_positive_int(right);
                        assert!(
                            (1..=99).contains(&p) && ![10, 25, 50, 75].contains(&p),
                            "p inválido em {ctx}"
                        );
                        assert!((10..=1000).contains(&val), "n fora de 10..=1000 em {ctx}");
                        assert_eq!(
                            (val * p) % 100,
                            0,
                            "n*p deve ser divisível por 100 em {ctx}"
                        );
                        assert_eq!(q.answer, Answer::Integer((val * p) / 100));
                    }
                    10 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_of"]);
                        let (left, right) = q.prompt.split_once(" × ").expect("p% × n");
                        let p = parse_positive_int(left.strip_suffix('%').expect("%"));
                        let val = parse_positive_int(right);
                        assert!(
                            (1..=99).contains(&p) && ![10, 25, 50, 75].contains(&p),
                            "p inválido em {ctx}"
                        );
                        assert!(
                            (10..=500).contains(&val) && val % 10 == 0,
                            "n inválido em {ctx}"
                        );
                        assert_ne!(
                            (val * p) % 100,
                            0,
                            "n*p NÃO pode ser divisível por 100 em {ctx}"
                        );
                        let expected = canonical_decimal(val * p, 2).expect("canonical");
                        assert!(
                            matches!(expected, Answer::Decimal { scale: 1, .. }),
                            "percent.10 deve ter 1 casa decimal exata: {ctx}"
                        );
                        assert_eq!(q.answer, expected);
                    }
                    11 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["percent_rate"]);
                        let frac_str = q.prompt.strip_suffix(" = __%").expect("sufixo = __%");
                        let (a_str, b_str) = frac_str.split_once('/').expect("a/b");
                        let a = parse_positive_int(a_str);
                        let b = parse_positive_int(b_str);
                        assert!(
                            [20, 25, 40, 50, 80, 100, 200].contains(&b),
                            "b inválido em {ctx}"
                        );
                        assert!(a >= 1 && a < b, "a deve satisfazer 1 <= a < b em {ctx}");
                        assert_eq!((100 * a) % b, 0, "100*a deve ser divisível por b em {ctx}");
                        if gcd_ref(a, b) > 1 {
                            saw_gcd_gt_1_in_11 = true;
                        } else {
                            saw_gcd_eq_1_in_11 = true;
                        }
                        assert_eq!(q.answer, Answer::Integer((100 * a) / b));
                    }
                    12 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_change"]);
                        let (left, right) = q.prompt.split_once(" + ").expect("n + p%");
                        let val = parse_positive_int(left);
                        let p = parse_positive_int(right.strip_suffix('%').expect("%"));
                        assert!([10, 20, 25, 50].contains(&p), "p inválido em {ctx}");
                        assert!((20..=400).contains(&val), "n fora de 20..=400 em {ctx}");
                        assert_eq!((val * p) % 100, 0);
                        assert_eq!(q.answer, Answer::Integer(val + (val * p) / 100));
                    }
                    13 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_change"]);
                        let (left, right) = q.prompt.split_once(" \u{2212} ").expect("n − p%");
                        let val = parse_positive_int(left);
                        let p = parse_positive_int(right.strip_suffix('%').expect("%"));
                        assert!([10, 20, 25, 50].contains(&p), "p inválido em {ctx}");
                        assert!((20..=400).contains(&val), "n fora de 20..=400 em {ctx}");
                        assert_eq!((val * p) % 100, 0);
                        assert_eq!(q.answer, Answer::Integer(val - (val * p) / 100));
                    }
                    14 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["percent_change"]);
                        let (val, p, is_add) = if let Some((l, r)) = q.prompt.split_once(" + ") {
                            saw_add_in_14 = true;
                            (
                                parse_positive_int(l),
                                parse_positive_int(r.strip_suffix('%').expect("%")),
                                true,
                            )
                        } else if let Some((l, r)) = q.prompt.split_once(" \u{2212} ") {
                            saw_sub_in_14 = true;
                            (
                                parse_positive_int(l),
                                parse_positive_int(r.strip_suffix('%').expect("%")),
                                false,
                            )
                        } else {
                            panic!("Operador inesperado em percent.14: {ctx}");
                        };
                        assert!(
                            (1..=50).contains(&p) && ![10, 20, 25, 50].contains(&p),
                            "p inválido em {ctx}"
                        );
                        assert!(
                            (10..=500).contains(&val) && val % 10 == 0,
                            "n inválido em {ctx}"
                        );
                        let total_hundredths = if is_add {
                            val * 100 + val * p
                        } else {
                            val * 100 - val * p
                        };
                        let expected = canonical_decimal(total_hundredths, 2).expect("canonical");
                        match &expected {
                            Answer::Integer(_) => saw_int_in_14 = true,
                            Answer::Decimal { .. } => saw_dec_in_14 = true,
                            _ => panic!("Formato inesperado em percent.14"),
                        }
                        assert_eq!(q.answer, expected, "Resposta divergente em {ctx}");
                    }
                    15 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["percent_inverse"]);
                        let (left, right) = q.prompt.split_once(" × __ = ").expect("p% × __ = r");
                        let p = parse_positive_int(left.strip_suffix('%').expect("%"));
                        let part = parse_positive_int(right);
                        assert!([10, 20, 25, 50, 75].contains(&p), "p inválido em {ctx}");
                        assert_eq!((part * 100) % p, 0);
                        let total = (part * 100) / p;
                        assert!((20..=400).contains(&total), "T fora de 20..=400 em {ctx}");
                        assert_eq!((total * p) % 100, 0);
                        assert_eq!(q.answer, Answer::Integer(total));
                    }
                    _ => unreachable!(),
                }
            }
        }

        // Determinismo e variação por seed
        let b0 = generate_block(&stage, 42, BLOCK_SIZE).expect("b0");
        let b0_rep = generate_block(&stage, 42, BLOCK_SIZE).expect("b0 rep");
        let b1 = generate_block(&stage, 43, BLOCK_SIZE).expect("b1");
        assert_eq!(b0, b0_rep, "Determinismo falhou em {stage}");
        assert_ne!(b0, b1, "Seeds distintas devem variar em {stage}");
    }

    assert!(
        saw_gcd_gt_1_in_11 && saw_gcd_eq_1_in_11,
        "percent.11 deve gerar tanto frações redutíveis (mdc > 1) quanto irredutíveis (mdc = 1)"
    );
    assert!(
        saw_add_in_14 && saw_sub_in_14,
        "percent.14 deve gerar tanto acréscimo quanto desconto"
    );
    assert!(
        saw_int_in_14 && saw_dec_in_14,
        "percent.14 deve gerar tanto respostas inteiras quanto decimais canônicas"
    );
}

#[test]
fn golden_snapshot_matches_engine_v5_percent_output() {
    let mut stages = BTreeMap::new();
    for num in 1..=15_u8 {
        let stage = StageId::new(Track::Percent, num).expect("percent stage");
        let block = generate_block(&stage, GOLDEN_V5_SEED, BLOCK_SIZE).expect("percent block");
        stages.insert(stage.to_string(), block);
    }

    let actual = GoldenSnapshot {
        engine_version: ENGINE_VERSION,
        seed: GOLDEN_V5_SEED,
        block_size: BLOCK_SIZE,
        stages,
    };

    if std::env::var("WRITE_GOLDEN_V5").as_deref() == Ok("1") {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/golden/engine_v5_percent.json"
        );
        let serialized = serde_json::to_string_pretty(&actual).expect("serialize golden v5");
        std::fs::write(path, format!("{serialized}\n")).expect("write golden v5");
        return;
    }

    let raw = include_str!("golden/engine_v5_percent.json");
    let expected: GoldenSnapshot =
        serde_json::from_str(raw).expect("Golden snapshot v5 percent JSON inválido");

    assert_eq!(expected.engine_version, 5);
    assert_eq!(expected.seed, GOLDEN_V5_SEED);
    assert_eq!(ENGINE_VERSION, 6);
    assert_eq!(expected.stages.len(), 15);
    assert_eq!(
        actual.stages, expected.stages,
        "A saída da trilha percent divergiu do snapshot golden v5 congelado!"
    );
}
