use degrau_core::engine::{
    canonical_decimal, check_answer, check_answer_detailed, generate_block, Answer, AnswerVerdict,
    IncorrectReason, Question, QuestionLayout, StageId, Track, ENGINE_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const GOLDEN_V4_SEED: u64 = 2026_1207;
const BLOCK_SIZE: usize = 20;

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct GoldenSnapshot {
    engine_version: u32,
    seed: u64,
    block_size: usize,
    stages: BTreeMap<String, Vec<Question>>,
}

/// Representação independente em inteiros escalados (zero float) para validar as 16 etapas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Dec {
    units: i128,
    scale: u8,
}

fn ref_pow10(scale: u8) -> i128 {
    10_i128.pow(u32::from(scale))
}

fn ref_gcd(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

impl Dec {
    fn from_str_strict(raw: &str) -> (Self, u8) {
        assert!(
            !raw.contains('.'),
            "Prompt deve usar vírgula, não ponto: '{raw}'"
        );
        assert!(
            !raw.starts_with(','),
            "Prompt não pode omitir 0 inicial: '{raw}'"
        );
        assert!(!raw.ends_with(','), "Prompt inválido: '{raw}'");

        if let Some((int_s, frac_s)) = raw.split_once(',') {
            assert!(!int_s.is_empty() && !frac_s.is_empty());
            assert!(
                int_s == "0" || !int_s.starts_with('0'),
                "Sem zeros à esquerda desnecessários: '{raw}'"
            );
            assert!(
                !frac_s.ends_with('0'),
                "Operando decimal não pode ter zero à direita: '{raw}'"
            );
            let scale = u8::try_from(frac_s.len()).expect("scale");
            let combined = format!("{int_s}{frac_s}");
            let units = combined.parse::<i128>().expect("units");
            assert!(units > 0);
            (Self { units, scale }, scale)
        } else {
            assert!(
                raw == "0" || !raw.starts_with('0'),
                "Inteiro sem zero à esquerda: '{raw}'"
            );
            let units = raw.parse::<i128>().expect("int");
            assert!(units > 0);
            (Self { units, scale: 0 }, 0)
        }
    }

    fn to_canonical_answer(self) -> Answer {
        let mut u = self.units;
        let mut s = self.scale;
        while s > 0 && u % 10 == 0 {
            u /= 10;
            s -= 1;
        }
        let u64v = i64::try_from(u).expect("cabe em i64");
        if s == 0 {
            Answer::Integer(u64v)
        } else {
            Answer::Decimal {
                units: u64v,
                scale: s,
            }
        }
    }

    fn add(self, other: Self) -> Self {
        let max_s = self.scale.max(other.scale);
        let a = self.units * ref_pow10(max_s - self.scale);
        let b = other.units * ref_pow10(max_s - other.scale);
        Self {
            units: a + b,
            scale: max_s,
        }
    }

    fn sub(self, other: Self) -> Self {
        let max_s = self.scale.max(other.scale);
        let a = self.units * ref_pow10(max_s - self.scale);
        let b = other.units * ref_pow10(max_s - other.scale);
        assert!(a > b, "Subtração deve resultar positiva");
        Self {
            units: a - b,
            scale: max_s,
        }
    }

    fn mul(self, other: Self) -> Self {
        Self {
            units: self.units * other.units,
            scale: self.scale + other.scale,
        }
    }

    /// Verifica `dividend == quotient * divisor` exatamente em inteiros (sem float).
    fn exact_div_matches(dividend: Self, divisor: Self, quotient: &Answer) -> bool {
        let q = match quotient {
            Answer::Integer(v) => Self {
                units: i128::from(*v),
                scale: 0,
            },
            Answer::Decimal { units, scale } => Self {
                units: i128::from(*units),
                scale: *scale,
            },
            _ => return false,
        };
        let prod = q.mul(divisor);
        let max_s = dividend.scale.max(prod.scale);
        dividend.units * ref_pow10(max_s - dividend.scale)
            == prod.units * ref_pow10(max_s - prod.scale)
    }

    fn cmp_value(self, other: Self) -> std::cmp::Ordering {
        let max_s = self.scale.max(other.scale);
        let a = self.units * ref_pow10(max_s - self.scale);
        let b = other.units * ref_pow10(max_s - other.scale);
        a.cmp(&b)
    }
}

#[test]
fn canonical_decimal_covers_trailing_zeros_integers_small_large_and_rejects_invalid() {
    let cases: &[(i64, u8, Answer, &str)] = &[
        (5, 1, Answer::Decimal { units: 5, scale: 1 }, "0,5"),
        (50, 2, Answer::Decimal { units: 5, scale: 1 }, "0,5"),
        (500, 3, Answer::Decimal { units: 5, scale: 1 }, "0,5"),
        (7, 2, Answer::Decimal { units: 7, scale: 2 }, "0,07"),
        (7, 3, Answer::Decimal { units: 7, scale: 3 }, "0,007"),
        (
            345,
            2,
            Answer::Decimal {
                units: 345,
                scale: 2,
            },
            "3,45",
        ),
        (
            3450,
            3,
            Answer::Decimal {
                units: 345,
                scale: 2,
            },
            "3,45",
        ),
        (10, 1, Answer::Integer(1), "1"),
        (200, 2, Answer::Integer(2), "2"),
        (345_000, 3, Answer::Integer(345), "345"),
        (
            123_456_789,
            3,
            Answer::Decimal {
                units: 123_456_789,
                scale: 3,
            },
            "123456,789",
        ),
        (999_990, 1, Answer::Integer(99_999), "99999"),
    ];

    for (units, scale, expected, expected_str) in cases {
        let got = canonical_decimal(*units, *scale).expect("decimal válido");
        assert_eq!(&got, expected, "canonical_decimal({units}, {scale})");
        assert_eq!(got.to_string(), *expected_str);
    }

    for (units, scale) in [(0, 0), (0, 1), (-5, 1), (1, 10), (100, 12)] {
        assert!(
            canonical_decimal(units, scale).is_err(),
            "canonical_decimal({units}, {scale}) deveria falhar"
        );
    }
}

#[test]
fn check_answer_decimal_full_matrix_and_coherence() {
    let q_half = Question {
        stage_id: StageId::new(Track::Decimals, 3).expect("stage"),
        prompt: "5/10".to_string(),
        answer: Answer::Decimal { units: 5, scale: 1 },
        error_tags: vec!["decimal_fraction".to_string()],
        layout: QuestionLayout::Equation,
    };

    let q_125 = Question {
        stage_id: StageId::new(Track::Decimals, 5).expect("stage"),
        prompt: "0,75 + 0,5".to_string(),
        answer: Answer::Decimal {
            units: 125,
            scale: 2,
        },
        error_tags: vec!["decimal_add".to_string()],
        layout: QuestionLayout::Equation,
    };

    let q_dec_int = Question {
        stage_id: StageId::new(Track::Decimals, 7).expect("stage"),
        prompt: "1,25 + 0,75".to_string(),
        answer: Answer::Integer(2),
        error_tags: vec!["decimal_add".to_string()],
        layout: QuestionLayout::Equation,
    };

    let q_dec_blank_int = Question {
        stage_id: StageId::new(Track::Decimals, 1).expect("stage"),
        prompt: "2,3 = __/10".to_string(),
        answer: Answer::Integer(23),
        error_tags: vec!["decimal_fraction".to_string()],
        layout: QuestionLayout::Blank,
    };

    let matrix: &[(&Question, &str, AnswerVerdict)] = &[
        // Esperado 0,5
        (&q_half, "0,5", AnswerVerdict::Correct),
        (&q_half, "0.5", AnswerVerdict::Correct),
        (&q_half, ",5", AnswerVerdict::Correct),
        (&q_half, ".5", AnswerVerdict::Correct),
        (&q_half, "0,50", AnswerVerdict::Correct),
        (&q_half, "0.500", AnswerVerdict::Correct),
        (&q_half, "00,5", AnswerVerdict::Correct),
        (&q_half, " 0,5 ", AnswerVerdict::Correct),
        (
            &q_half,
            "1/2",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "5/10",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "5",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0,05",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        // Esperado 1,25
        (&q_125, "1,25", AnswerVerdict::Correct),
        (&q_125, "1.25", AnswerVerdict::Correct),
        (&q_125, "1,250", AnswerVerdict::Correct),
        (&q_125, "001,25", AnswerVerdict::Correct),
        (
            &q_125,
            "125",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_125,
            "5/4",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        // Esperado inteiro 2 em etapa decimals (aceita "2,0", "2.00", "02")
        (&q_dec_int, "2", AnswerVerdict::Correct),
        (&q_dec_int, "02", AnswerVerdict::Correct),
        (&q_dec_int, "2,0", AnswerVerdict::Correct),
        (&q_dec_int, "2.00", AnswerVerdict::Correct),
        (&q_dec_int, "002,000", AnswerVerdict::Correct),
        (
            &q_dec_int,
            "4/2",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_dec_int,
            "2,1",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_dec_int,
            "2,",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        // Etapa 01 blank inteiro 23
        (&q_dec_blank_int, "23", AnswerVerdict::Correct),
        (&q_dec_blank_int, "23,0", AnswerVerdict::Correct),
        (
            &q_dec_blank_int,
            "2,3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        // Entradas inválidas (sem panic; todas Wrong)
        (
            &q_half,
            "",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "   ",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "abc",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0,5a",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "5,",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "5.",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            ",",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            ".",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0,5,0",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0.5,0",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0,,5",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "+0,5",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "-0,5",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0 5",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0, 5",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0 ,5",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0000000005",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_half,
            "0,500000000",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_125,
            "1234567890",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_125,
            "12345,67890",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
    ];

    for (q, given, expected_verdict) in matrix {
        let got = check_answer_detailed(q, given);
        assert_eq!(
            &got, expected_verdict,
            "check_answer_detailed(answer={}, given='{}')",
            q.answer, given
        );
        assert_ne!(
            got,
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
            "Decimais nunca devem retornar NotSimplified"
        );
        assert_eq!(
            check_answer(q, given),
            matches!(got, AnswerVerdict::Correct),
            "Coerência check_answer vs check_answer_detailed para '{given}'"
        );
    }
}

#[test]
fn decimals_16_stages_1000_seeds_exhaustive_independent_scaled_integer_validation() {
    const {
        assert!(ENGINE_VERSION >= 4);
    }

    for stage_num in 1..=16_u8 {
        let stage = StageId::new(Track::Decimals, stage_num).expect("valid decimals stage");
        let mut saw_add_07 = false;
        let mut saw_sub_07 = false;
        let mut saw_add_08 = false;
        let mut saw_sub_08 = false;
        let mut saw_int_vs_1_in_08 = false;
        let mut saw_add_09 = false;
        let mut saw_sub_09 = false;
        let mut saw_int_in_11 = false;
        let mut saw_dec_in_11 = false;
        let mut saw_int_left_12 = false;
        let mut saw_int_right_12 = false;
        let mut saw_int_q_16 = false;
        let mut saw_dec_q_16 = false;

        for seed in 0..1000_u64 {
            let block = generate_block(&stage, seed, BLOCK_SIZE)
                .unwrap_or_else(|e| panic!("Falha em {stage} seed {seed}: {e}"));
            assert_eq!(block.len(), BLOCK_SIZE);

            let unique: HashSet<&str> = block.iter().map(|q| q.prompt.as_str()).collect();
            assert_eq!(
                unique.len(),
                BLOCK_SIZE,
                "Repetição dentro do bloco em {stage} seed {seed}"
            );

            for q in &block {
                assert_eq!(q.stage_id, stage);
                assert_eq!(q.prompt, q.prompt.trim());
                assert!(
                    !q.prompt.contains('.'),
                    "Prompt não pode conter ponto: '{}'",
                    q.prompt
                );

                // Display da própria resposta deve sempre validar como Correct (tanto com vírgula quanto com ponto)
                let disp = q.answer.to_string();
                assert!(
                    check_answer(q, &disp),
                    "Display '{}' deve validar em {stage} ('{}')",
                    disp,
                    q.prompt
                );
                assert!(
                    check_answer(q, &disp.replace(',', ".")),
                    "Display com ponto '{}' deve validar em {stage}",
                    disp
                );

                // Forma canônica da resposta
                match &q.answer {
                    Answer::Integer(v) => assert!(*v > 0),
                    Answer::Decimal { units, scale } => {
                        assert!(*units > 0 && *scale >= 1 && *scale <= 9);
                        assert_ne!(
                            *units % 10,
                            0,
                            "Resposta decimal não pode ter zero à direita"
                        );
                    }
                    other => panic!("Decimais só produzem Integer ou Decimal, obteve {other:?}"),
                }

                match stage_num {
                    1 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["decimal_fraction"]);
                        let left = q.prompt.strip_suffix(" = __/10").expect("w,u = __/10");
                        let (d, s) = Dec::from_str_strict(left);
                        assert_eq!(s, 1);
                        assert!((1..=39).contains(&d.units) && d.units % 10 != 0);
                        assert_eq!(
                            q.answer,
                            Answer::Integer(i64::try_from(d.units).expect("i64"))
                        );
                    }
                    2 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["decimal_fraction"]);
                        let left = q.prompt.strip_suffix(" = __/100").expect("w,cc = __/100");
                        let (d, s) = Dec::from_str_strict(left);
                        assert_eq!(s, 2);
                        assert!((1..=299).contains(&d.units) && d.units % 10 != 0);
                        assert_eq!(
                            q.answer,
                            Answer::Integer(i64::try_from(d.units).expect("i64"))
                        );
                    }
                    3 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_fraction"]);
                        let (ns, ds) = q.prompt.split_once('/').expect("n/d");
                        let num: i64 = ns.parse().expect("n");
                        let den: i64 = ds.parse().expect("d");
                        assert!(matches!(den, 10 | 100 | 1000));
                        assert!(num >= 1 && num < den);
                        if den >= 100 {
                            assert_ne!(num % 10, 0);
                        }
                        let scale = match den {
                            10 => 1,
                            100 => 2,
                            1000 => 3,
                            _ => unreachable!(),
                        };
                        assert_eq!(
                            q.answer,
                            Dec {
                                units: i128::from(num),
                                scale
                            }
                            .to_canonical_answer()
                        );
                    }
                    4 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_fraction"]);
                        let (ns, ds) = q.prompt.split_once('/').expect("n/d");
                        let num: i64 = ns.parse().expect("n");
                        let den: i64 = ds.parse().expect("d");
                        assert!(matches!(den, 2 | 4 | 5 | 8 | 20 | 25));
                        assert!(num >= 1 && num < den && ref_gcd(num, den) == 1);
                        let expected = Dec {
                            units: i128::from(num) * i128::from(1000 / den),
                            scale: 3,
                        }
                        .to_canonical_answer();
                        assert_eq!(q.answer, expected);
                    }
                    5 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_add"]);
                        let (ls, rs) = q.prompt.split_once(" + ").expect("a + b");
                        let (a, sa) = Dec::from_str_strict(ls);
                        let (b, sb) = Dec::from_str_strict(rs);
                        assert_eq!(sa, 1);
                        assert_eq!(sb, 1);
                        assert!((1..=99).contains(&a.units) && (1..=99).contains(&b.units));
                        assert_eq!(q.answer, a.add(b).to_canonical_answer());
                    }
                    6 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_add"]);
                        let (ls, rs) = q.prompt.split_once(" − ").expect("a − b");
                        let (a, sa) = Dec::from_str_strict(ls);
                        let (b, sb) = Dec::from_str_strict(rs);
                        assert_eq!(sa, 1);
                        assert_eq!(sb, 1);
                        assert!(a.units > b.units);
                        assert_eq!(q.answer, a.sub(b).to_canonical_answer());
                    }
                    7 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_add"]);
                        if let Some((ls, rs)) = q.prompt.split_once(" + ") {
                            saw_add_07 = true;
                            let (a, sa) = Dec::from_str_strict(ls);
                            let (b, sb) = Dec::from_str_strict(rs);
                            assert_eq!(sa, 2);
                            assert_eq!(sb, 2);
                            assert!(a.units <= 2000 && b.units <= 2000);
                            assert_eq!(q.answer, a.add(b).to_canonical_answer());
                        } else if let Some((ls, rs)) = q.prompt.split_once(" − ") {
                            saw_sub_07 = true;
                            let (a, sa) = Dec::from_str_strict(ls);
                            let (b, sb) = Dec::from_str_strict(rs);
                            assert_eq!(sa, 2);
                            assert_eq!(sb, 2);
                            assert!(a.units <= 2000 && b.units <= 2000 && a.units > b.units);
                            assert_eq!(q.answer, a.sub(b).to_canonical_answer());
                        } else {
                            panic!("Operador inesperado em decimals.07: '{}'", q.prompt);
                        }
                    }
                    8 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_add"]);
                        let limit20 = Dec {
                            units: 20,
                            scale: 0,
                        };
                        let (a, sa, b, sb, is_add) =
                            if let Some((ls, rs)) = q.prompt.split_once(" + ") {
                                saw_add_08 = true;
                                let (a, sa) = Dec::from_str_strict(ls);
                                let (b, sb) = Dec::from_str_strict(rs);
                                (a, sa, b, sb, true)
                            } else if let Some((ls, rs)) = q.prompt.split_once(" − ") {
                                saw_sub_08 = true;
                                let (a, sa) = Dec::from_str_strict(ls);
                                let (b, sb) = Dec::from_str_strict(rs);
                                (a, sa, b, sb, false)
                            } else {
                                panic!("Operador inesperado em decimals.08: '{}'", q.prompt);
                            };
                        assert_ne!(sa, sb, "decimals.08 exige casas diferentes");
                        assert!(sa <= 2 && sb <= 2);
                        if (sa == 0 && sb == 1) || (sa == 1 && sb == 0) {
                            saw_int_vs_1_in_08 = true;
                        }
                        assert!(a.cmp_value(limit20) != std::cmp::Ordering::Greater);
                        assert!(b.cmp_value(limit20) != std::cmp::Ordering::Greater);
                        let expected = if is_add { a.add(b) } else { a.sub(b) };
                        assert_eq!(q.answer, expected.to_canonical_answer());
                    }
                    9 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_add"]);
                        let limit100 = Dec {
                            units: 100,
                            scale: 0,
                        };
                        let (a, sa, b, sb, is_add) =
                            if let Some((ls, rs)) = q.prompt.split_once(" + ") {
                                saw_add_09 = true;
                                let (a, sa) = Dec::from_str_strict(ls);
                                let (b, sb) = Dec::from_str_strict(rs);
                                (a, sa, b, sb, true)
                            } else if let Some((ls, rs)) = q.prompt.split_once(" − ") {
                                saw_sub_09 = true;
                                let (a, sa) = Dec::from_str_strict(ls);
                                let (b, sb) = Dec::from_str_strict(rs);
                                (a, sa, b, sb, false)
                            } else {
                                panic!("Operador inesperado em decimals.09: '{}'", q.prompt);
                            };
                        assert!((1..=2).contains(&sa) && (1..=2).contains(&sb));
                        assert!(a.cmp_value(limit100) == std::cmp::Ordering::Less);
                        assert!(b.cmp_value(limit100) == std::cmp::Ordering::Less);
                        let expected = if is_add { a.add(b) } else { a.sub(b) };
                        assert!(expected.cmp_value(limit100) != std::cmp::Ordering::Greater);
                        assert_eq!(q.answer, expected.to_canonical_answer());
                    }
                    10 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_shift"]);
                        let (ls, rs) = q.prompt.split_once(" × ").expect("d × 10^k");
                        let (d, sd) = Dec::from_str_strict(ls);
                        assert!((1..=3).contains(&sd));
                        assert!(
                            d.cmp_value(Dec {
                                units: 100,
                                scale: 0
                            }) == std::cmp::Ordering::Less
                        );
                        let (f, sf) = Dec::from_str_strict(rs);
                        assert_eq!(sf, 0);
                        assert!(matches!(f.units, 10 | 100 | 1000));
                        assert_eq!(q.answer, d.mul(f).to_canonical_answer());
                    }
                    11 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_shift"]);
                        let (ls, rs) = q.prompt.split_once(" ÷ ").expect("x ÷ 10^k");
                        let (x, sx) = Dec::from_str_strict(ls);
                        if sx == 0 {
                            saw_int_in_11 = true;
                            assert!((2..=99_999).contains(&x.units));
                        } else {
                            saw_dec_in_11 = true;
                            assert!((1..=3).contains(&sx));
                        }
                        let (f, sf) = Dec::from_str_strict(rs);
                        assert_eq!(sf, 0);
                        assert!(matches!(f.units, 10 | 100 | 1000));
                        assert!(Dec::exact_div_matches(x, f, &q.answer));
                    }
                    12 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_mul"]);
                        let (ls, rs) = q.prompt.split_once(" × ").expect("d × n ou n × d");
                        let (l, sl) = Dec::from_str_strict(ls);
                        let (r, sr) = Dec::from_str_strict(rs);
                        let (d, n) = if sl == 0 && sr == 1 {
                            saw_int_left_12 = true;
                            (r, l)
                        } else if sl == 1 && sr == 0 {
                            saw_int_right_12 = true;
                            (l, r)
                        } else {
                            panic!("Formato inesperado em decimals.12: '{}'", q.prompt);
                        };
                        assert!((2..=99).contains(&d.units) && d.units % 10 != 0);
                        assert!((2..=9).contains(&n.units));
                        assert_eq!(q.answer, d.mul(n).to_canonical_answer());
                    }
                    13 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_mul"]);
                        let (ls, rs) = q.prompt.split_once(" × ").expect("a × b");
                        let (a, sa) = Dec::from_str_strict(ls);
                        let (b, sb) = Dec::from_str_strict(rs);
                        assert_eq!(sa, 1);
                        assert_eq!(sb, 1);
                        assert!((2..=99).contains(&a.units) && (2..=99).contains(&b.units));
                        assert_eq!(q.answer, a.mul(b).to_canonical_answer());
                    }
                    14 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_div"]);
                        let (ls, rs) = q.prompt.split_once(" ÷ ").expect("a ÷ n");
                        let (a, _) = Dec::from_str_strict(ls);
                        let (n, sn) = Dec::from_str_strict(rs);
                        assert_eq!(sn, 0);
                        assert!((2..=9).contains(&n.units));
                        assert!(matches!(q.answer, Answer::Decimal { scale: 1 | 2, .. }));
                        assert!(Dec::exact_div_matches(a, n, &q.answer));
                    }
                    15 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_div"]);
                        let (ls, rs) = q.prompt.split_once(" ÷ ").expect("n ÷ d");
                        let (num, sn) = Dec::from_str_strict(ls);
                        let (den, sd) = Dec::from_str_strict(rs);
                        assert_eq!(sn, 0);
                        assert_eq!(sd, 0);
                        assert!((1..=200).contains(&num.units));
                        assert!(matches!(den.units, 2 | 4 | 5 | 8 | 20 | 25));
                        assert_ne!(num.units % den.units, 0);
                        assert!(matches!(q.answer, Answer::Decimal { scale: 1..=3, .. }));
                        assert!(Dec::exact_div_matches(num, den, &q.answer));
                    }
                    16 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["decimal_div"]);
                        let (ls, rs) = q.prompt.split_once(" ÷ ").expect("a ÷ b");
                        let (a, _) = Dec::from_str_strict(ls);
                        let (b, sb) = Dec::from_str_strict(rs);
                        assert_eq!(sb, 1);
                        assert!((2..=99).contains(&b.units));
                        match q.answer {
                            Answer::Integer(v) => {
                                saw_int_q_16 = true;
                                assert!((2..=50).contains(&v));
                            }
                            Answer::Decimal { units, scale } => {
                                saw_dec_q_16 = true;
                                assert_eq!(scale, 1);
                                assert!((2..=99).contains(&units));
                            }
                            _ => panic!("Resposta inválida em decimals.16"),
                        }
                        assert!(Dec::exact_div_matches(a, b, &q.answer));
                    }
                    _ => unreachable!(),
                }
            }
        }

        // Determinismo e variação entre seeds
        let b0 = generate_block(&stage, 42, BLOCK_SIZE).expect("b0");
        let b0_rep = generate_block(&stage, 42, BLOCK_SIZE).expect("b0 rep");
        let b1 = generate_block(&stage, 43, BLOCK_SIZE).expect("b1");
        assert_eq!(b0, b0_rep, "Determinismo falhou em {stage}");
        assert_ne!(b0, b1, "Seeds distintas devem variar em {stage}");

        if stage_num == 7 {
            assert!(saw_add_07 && saw_sub_07);
        }
        if stage_num == 8 {
            assert!(saw_add_08 && saw_sub_08 && saw_int_vs_1_in_08);
        }
        if stage_num == 9 {
            assert!(saw_add_09 && saw_sub_09);
        }
        if stage_num == 11 {
            assert!(saw_int_in_11 && saw_dec_in_11);
        }
        if stage_num == 12 {
            assert!(saw_int_left_12 && saw_int_right_12);
        }
        if stage_num == 16 {
            assert!(saw_int_q_16 && saw_dec_q_16);
        }
    }
}

#[test]
fn golden_snapshot_matches_engine_v4_decimals_output() {
    let mut stages = BTreeMap::new();
    for num in 1..=16_u8 {
        let stage = StageId::new(Track::Decimals, num).expect("decimals stage");
        let block = generate_block(&stage, GOLDEN_V4_SEED, BLOCK_SIZE).expect("decimals block");
        stages.insert(stage.to_string(), block);
    }

    let actual = GoldenSnapshot {
        engine_version: ENGINE_VERSION,
        seed: GOLDEN_V4_SEED,
        block_size: BLOCK_SIZE,
        stages,
    };

    let raw = include_str!("golden/engine_v4_decimals.json");
    let expected: GoldenSnapshot =
        serde_json::from_str(raw).expect("Golden snapshot v4 decimals JSON inválido");

    assert_eq!(expected.engine_version, 4);
    assert_eq!(expected.seed, GOLDEN_V4_SEED);
    assert_eq!(ENGINE_VERSION, 6);
    assert_eq!(expected.stages.len(), 16);
    assert_eq!(
        actual.stages, expected.stages,
        "A saída da trilha decimals divergiu do snapshot golden v4 congelado!"
    );
}
