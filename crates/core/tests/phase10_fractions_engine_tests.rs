use degrau_core::engine::{
    canonical, check_answer, check_answer_detailed, generate_block, Answer, AnswerVerdict,
    IncorrectReason, Question, QuestionLayout, StageId, Track, ENGINE_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const GOLDEN_V3_SEED: u64 = 2026_1206;
const BLOCK_SIZE: usize = 20;

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct GoldenSnapshot {
    engine_version: u32,
    seed: u64,
    block_size: usize,
    stages: BTreeMap<String, Vec<Question>>,
}

/// Implementação independente de MDC para o avaliador racional dos testes.
fn ref_gcd(mut a: i64, mut b: i64) -> i64 {
    assert!(a > 0 && b > 0);
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Implementação independente de fração racional positiva para validar os 16 geradores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rat {
    num: i64,
    den: i64,
}

impl Rat {
    fn new(num: i64, den: i64) -> Self {
        assert!(
            num > 0 && den > 0,
            "Racional deve ser positivo: {num}/{den}"
        );
        let g = ref_gcd(num, den);
        Self {
            num: num / g,
            den: den / g,
        }
    }

    fn add(self, other: Self) -> Self {
        Self::new(
            self.num * other.den + other.num * self.den,
            self.den * other.den,
        )
    }

    fn sub(self, other: Self) -> Self {
        let n = self.num * other.den - other.num * self.den;
        assert!(n > 0, "Subtração deve resultar positiva");
        Self::new(n, self.den * other.den)
    }

    fn mul(self, other: Self) -> Self {
        Self::new(self.num * other.num, self.den * other.den)
    }

    fn div(self, other: Self) -> Self {
        Self::new(self.num * other.den, self.den * other.num)
    }

    fn to_canonical_answer(self) -> Answer {
        if self.den == 1 {
            Answer::Integer(self.num)
        } else if self.num < self.den {
            Answer::Fraction {
                numerator: self.num,
                denominator: self.den,
            }
        } else {
            Answer::Mixed {
                whole: self.num / self.den,
                numerator: self.num % self.den,
                denominator: self.den,
            }
        }
    }
}

fn parse_raw_fraction(raw: &str) -> (i64, i64) {
    let (n, d) = raw
        .split_once('/')
        .unwrap_or_else(|| panic!("Esperada fração 'a/b', recebeu '{raw}'"));
    let num = n
        .parse::<i64>()
        .unwrap_or_else(|_| panic!("Numerador inválido em '{raw}'"));
    let den = d
        .parse::<i64>()
        .unwrap_or_else(|_| panic!("Denominador inválido em '{raw}'"));
    assert!(num > 0 && den > 0, "Fração positiva esperada em '{raw}'");
    (num, den)
}

fn parse_raw_mixed(raw: &str) -> (i64, i64, i64) {
    let parts: Vec<&str> = raw.split(' ').collect();
    assert_eq!(
        parts.len(),
        2,
        "Número misto esperado no formato 'w a/b', recebeu '{raw}'"
    );
    let whole = parts[0].parse::<i64>().expect("parte inteira válida");
    let (num, den) = parse_raw_fraction(parts[1]);
    assert!(whole >= 1 && num >= 1 && num < den);
    (whole, num, den)
}

#[test]
fn canonical_covers_proper_integer_mixed_reductions_and_rejects_invalid() {
    let cases: &[(i64, i64, Answer)] = &[
        (
            1,
            2,
            Answer::Fraction {
                numerator: 1,
                denominator: 2,
            },
        ),
        (
            2,
            4,
            Answer::Fraction {
                numerator: 1,
                denominator: 2,
            },
        ),
        (
            6,
            9,
            Answer::Fraction {
                numerator: 2,
                denominator: 3,
            },
        ),
        (
            12,
            18,
            Answer::Fraction {
                numerator: 2,
                denominator: 3,
            },
        ),
        (3, 3, Answer::Integer(1)),
        (4, 2, Answer::Integer(2)),
        (12, 4, Answer::Integer(3)),
        (5, 1, Answer::Integer(5)),
        (
            7,
            4,
            Answer::Mixed {
                whole: 1,
                numerator: 3,
                denominator: 4,
            },
        ),
        (
            6,
            4,
            Answer::Mixed {
                whole: 1,
                numerator: 1,
                denominator: 2,
            },
        ),
        (
            10,
            4,
            Answer::Mixed {
                whole: 2,
                numerator: 1,
                denominator: 2,
            },
        ),
        (
            15,
            6,
            Answer::Mixed {
                whole: 2,
                numerator: 1,
                denominator: 2,
            },
        ),
        (
            25,
            10,
            Answer::Mixed {
                whole: 2,
                numerator: 1,
                denominator: 2,
            },
        ),
        (
            35,
            12,
            Answer::Mixed {
                whole: 2,
                numerator: 11,
                denominator: 12,
            },
        ),
    ];

    for (num, den, expected) in cases {
        let got = canonical(*num, *den).expect("racional positivo válido");
        assert_eq!(&got, expected, "canonical({num}, {den})");
    }

    for (num, den) in [(0, 1), (0, 5), (1, 0), (0, 0), (-1, 2), (1, -2), (-3, -4)] {
        assert!(
            canonical(num, den).is_err(),
            "canonical({num}, {den}) deveria falhar"
        );
    }
}

#[test]
fn check_answer_detailed_full_matrix_and_coherence_with_check_answer() {
    let q_frac = Question {
        stage_id: StageId::new(Track::Fractions, 3).expect("stage"),
        prompt: "4/6".to_string(),
        answer: Answer::Fraction {
            numerator: 2,
            denominator: 3,
        },
        error_tags: vec!["simplify".to_string()],
        layout: QuestionLayout::Equation,
    };

    let q_mixed = Question {
        stage_id: StageId::new(Track::Fractions, 8).expect("stage"),
        prompt: "7/4".to_string(),
        answer: Answer::Mixed {
            whole: 1,
            numerator: 3,
            denominator: 4,
        },
        error_tags: vec!["mixed".to_string()],
        layout: QuestionLayout::Equation,
    };

    let q_mixed_half = Question {
        stage_id: StageId::new(Track::Fractions, 10).expect("stage"),
        prompt: "3/4 + 3/4".to_string(),
        answer: Answer::Mixed {
            whole: 1,
            numerator: 1,
            denominator: 2,
        },
        error_tags: vec!["mixed".to_string()],
        layout: QuestionLayout::Equation,
    };

    let q_int = Question {
        stage_id: StageId::new(Track::Fractions, 16).expect("stage"),
        prompt: "3/4 ÷ 3/8".to_string(),
        answer: Answer::Integer(2),
        error_tags: vec!["frac_div".to_string()],
        layout: QuestionLayout::Equation,
    };

    let q_rem = Question {
        stage_id: StageId::new(Track::Division, 3).expect("stage"),
        prompt: "17 ÷ 3".to_string(),
        answer: Answer::QuotientRemainder {
            quotient: 5,
            remainder: 2,
        },
        error_tags: vec!["remainder".to_string()],
        layout: QuestionLayout::Equation,
    };

    let matrix: &[(&Question, &str, AnswerVerdict)] = &[
        // Fraction expected (2/3)
        (&q_frac, "2/3", AnswerVerdict::Correct),
        (&q_frac, " 2/3 ", AnswerVerdict::Correct),
        (&q_frac, "2 / 3", AnswerVerdict::Correct),
        (&q_frac, "2 /3", AnswerVerdict::Correct),
        (&q_frac, "2/ 3", AnswerVerdict::Correct),
        (
            &q_frac,
            "4/6",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_frac,
            "6/9",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_frac,
            "0 2/3",
            AnswerVerdict::Incorrect(IncorrectReason::WrongFormat),
        ),
        (
            &q_frac,
            "1/3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "2",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "   ",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "2/0",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "0/3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "//",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "2/3/4",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "-2/3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "2/-3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "abc",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "1 2 3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "1234567/3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_frac,
            "2/1234567",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        // Mixed expected (1 3/4)
        (&q_mixed, "1 3/4", AnswerVerdict::Correct),
        (&q_mixed, " 1   3 / 4 ", AnswerVerdict::Correct),
        (
            &q_mixed,
            "7/4",
            AnswerVerdict::Incorrect(IncorrectReason::WrongFormat),
        ),
        (
            &q_mixed,
            "14/8",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_mixed,
            "1 6/8",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_mixed,
            "0 7/4",
            AnswerVerdict::Incorrect(IncorrectReason::WrongFormat),
        ),
        (
            &q_mixed,
            "1 2/4",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_mixed,
            "2 3/4",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_mixed,
            "1",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_mixed,
            "1 3/0",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        // Mixed expected (1 1/2)
        (&q_mixed_half, "1 1/2", AnswerVerdict::Correct),
        (
            &q_mixed_half,
            "3/2",
            AnswerVerdict::Incorrect(IncorrectReason::WrongFormat),
        ),
        (
            &q_mixed_half,
            "6/4",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_mixed_half,
            "1 2/4",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        // Integer expected (2)
        (&q_int, "2", AnswerVerdict::Correct),
        (&q_int, " 2 ", AnswerVerdict::Correct),
        (
            &q_int,
            "2/1",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_int,
            "4/2",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_int,
            "6/3",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_int,
            "1 2/2",
            AnswerVerdict::Incorrect(IncorrectReason::NotSimplified),
        ),
        (
            &q_int,
            "3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_int,
            "3/2",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_int,
            "2/0",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        // QuotientRemainder expected (5 r 2)
        (&q_rem, "5 r 2", AnswerVerdict::Correct),
        (&q_rem, "5R2", AnswerVerdict::Correct),
        (
            &q_rem,
            "5 r 3",
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
        ),
        (
            &q_rem,
            "5/2",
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
        assert_eq!(
            check_answer(q, given),
            matches!(got, AnswerVerdict::Correct),
            "Coerência check_answer vs check_answer_detailed para given='{}'",
            given
        );
    }

    // Formatação Display das respostas
    assert_eq!(q_frac.answer.to_string(), "2/3");
    assert_eq!(q_mixed.answer.to_string(), "1 3/4");
    assert_eq!(q_int.answer.to_string(), "2");
}

#[test]
fn fractions_16_stages_1000_seeds_exhaustive_independent_rational_validation() {
    assert_eq!(ENGINE_VERSION, 3);

    for stage_num in 1..=16_u8 {
        let stage = StageId::new(Track::Fractions, stage_num).expect("valid fractions stage");
        let mut saw_int_left_in_15 = false;
        let mut saw_int_right_in_15 = false;
        let mut saw_num_blank_in_02 = false;
        let mut saw_den_blank_in_02 = false;
        let mut saw_add_in_07 = false;
        let mut saw_sub_in_07 = false;
        let mut saw_add_in_11 = false;
        let mut saw_sub_in_11 = false;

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
                    check_answer(q, &q.answer.to_string()),
                    "Display da própria resposta deve validar em {stage}: '{}' -> '{}'",
                    q.prompt,
                    q.answer
                );

                // Validação canônica da resposta produzida
                match &q.answer {
                    Answer::Integer(v) => assert!(*v >= 1, "Resposta inteira positiva em {stage}"),
                    Answer::Fraction {
                        numerator,
                        denominator,
                    } => {
                        assert!(*numerator >= 1 && *numerator < *denominator);
                        assert_eq!(ref_gcd(*numerator, *denominator), 1);
                    }
                    Answer::Mixed {
                        whole,
                        numerator,
                        denominator,
                    } => {
                        assert!(*whole >= 1 && *numerator >= 1 && *numerator < *denominator);
                        assert_eq!(ref_gcd(*numerator, *denominator), 1);
                    }
                    Answer::QuotientRemainder { .. } => {
                        panic!("Frações nunca produzem QuotientRemainder")
                    }
                }

                match stage_num {
                    1 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["equiv"]);
                        let (left, right) = q.prompt.split_once(" = ").expect("a/b = __/d");
                        let (a, b) = parse_raw_fraction(left);
                        assert!(a >= 1 && a < b && b <= 6 && ref_gcd(a, b) == 1);
                        let d: i64 = right.strip_prefix("__/").expect("__/d").parse().expect("d");
                        assert_eq!(d % b, 0);
                        let k = d / b;
                        assert!((2..=5).contains(&k));
                        assert_eq!(q.answer, Answer::Integer(a * k));
                    }
                    2 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["equiv"]);
                        let (left, right) = q.prompt.split_once(" = ").expect("a/b = ...");
                        let (a, b) = parse_raw_fraction(left);
                        assert!(a >= 1 && a < b && b <= 9 && ref_gcd(a, b) == 1);
                        if let Some(d_str) = right.strip_prefix("__/") {
                            saw_num_blank_in_02 = true;
                            let d: i64 = d_str.parse().expect("d");
                            assert_eq!(d % b, 0);
                            let k = d / b;
                            assert!((2..=6).contains(&k));
                            assert_eq!(q.answer, Answer::Integer(a * k));
                        } else if let Some(c_str) = right.strip_suffix("/__") {
                            saw_den_blank_in_02 = true;
                            let c: i64 = c_str.parse().expect("c");
                            assert_eq!(c % a, 0);
                            let k = c / a;
                            assert!((2..=6).contains(&k));
                            assert_eq!(q.answer, Answer::Integer(b * k));
                        } else {
                            panic!("Formato inesperado em fractions.02: '{}'", q.prompt);
                        }
                    }
                    3 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["simplify"]);
                        let (num, den) = parse_raw_fraction(&q.prompt);
                        assert!(num < den && den <= 27);
                        let g = ref_gcd(num, den);
                        assert!(matches!(g, 2 | 3), "g={g} em fractions.03 '{}'", q.prompt);
                        let reduced = Rat::new(num, den);
                        assert!((2..=9).contains(&reduced.den));
                        assert_eq!(q.answer, reduced.to_canonical_answer());
                    }
                    4 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["simplify"]);
                        let (num, den) = parse_raw_fraction(&q.prompt);
                        assert!(num < den && den <= 60);
                        let g = ref_gcd(num, den);
                        assert!(
                            (2..=10).contains(&g),
                            "g={g} em fractions.04 '{}'",
                            q.prompt
                        );
                        let reduced = Rat::new(num, den);
                        assert!((2..=12).contains(&reduced.den));
                        assert_eq!(q.answer, reduced.to_canonical_answer());
                    }
                    5 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_same_den"]);
                        let (l, r) = q.prompt.split_once(" + ").expect("a/d + b/d");
                        let (a, d1) = parse_raw_fraction(l);
                        let (b, d2) = parse_raw_fraction(r);
                        assert_eq!(d1, d2);
                        assert!((3..=12).contains(&d1));
                        assert!(a + b < d1);
                        assert_eq!(
                            ref_gcd(a + b, d1),
                            1,
                            "fractions.05 não deve precisar simplificar"
                        );
                        assert_eq!(
                            q.answer,
                            Rat::new(a, d1).add(Rat::new(b, d2)).to_canonical_answer()
                        );
                    }
                    6 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_same_den"]);
                        let (l, r) = q.prompt.split_once(" − ").expect("a/d − b/d");
                        let (a, d1) = parse_raw_fraction(l);
                        let (b, d2) = parse_raw_fraction(r);
                        assert_eq!(d1, d2);
                        assert!((3..=12).contains(&d1));
                        assert!(a > b && a < d1);
                        assert_eq!(
                            ref_gcd(a - b, d1),
                            1,
                            "fractions.06 não deve precisar simplificar"
                        );
                        assert_eq!(
                            q.answer,
                            Rat::new(a, d1).sub(Rat::new(b, d2)).to_canonical_answer()
                        );
                    }
                    7 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_same_den", "simplify"]);
                        if let Some((l, r)) = q.prompt.split_once(" + ") {
                            saw_add_in_07 = true;
                            let (a, d1) = parse_raw_fraction(l);
                            let (b, d2) = parse_raw_fraction(r);
                            assert_eq!(d1, d2);
                            assert!((4..=12).contains(&d1));
                            assert!(a + b <= d1);
                            assert!(
                                ref_gcd(a + b, d1) > 1,
                                "fractions.07 deve sempre exigir simplificação: '{}'",
                                q.prompt
                            );
                            assert_eq!(
                                q.answer,
                                Rat::new(a, d1).add(Rat::new(b, d2)).to_canonical_answer()
                            );
                        } else if let Some((l, r)) = q.prompt.split_once(" − ") {
                            saw_sub_in_07 = true;
                            let (a, d1) = parse_raw_fraction(l);
                            let (b, d2) = parse_raw_fraction(r);
                            assert_eq!(d1, d2);
                            assert!((4..=12).contains(&d1));
                            assert!(a > b && a < d1);
                            assert!(
                                ref_gcd(a - b, d1) > 1,
                                "fractions.07 deve sempre exigir simplificação: '{}'",
                                q.prompt
                            );
                            assert_eq!(
                                q.answer,
                                Rat::new(a, d1).sub(Rat::new(b, d2)).to_canonical_answer()
                            );
                        } else {
                            panic!("Operador inesperado em fractions.07: '{}'", q.prompt);
                        }
                    }
                    8 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["mixed"]);
                        let (num, den) = parse_raw_fraction(&q.prompt);
                        assert!((2..=9).contains(&den));
                        assert!(num > den && num <= 60 && num % den != 0);
                        assert_eq!(ref_gcd(num % den, den), 1);
                        assert!(matches!(q.answer, Answer::Mixed { .. }));
                        assert_eq!(q.answer, Rat::new(num, den).to_canonical_answer());
                    }
                    9 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["mixed"]);
                        let (left, right) = q.prompt.split_once(" = ").expect("w a/b = __/b");
                        let (w, a, b) = parse_raw_mixed(left);
                        assert!((1..=9).contains(&w));
                        assert!((2..=9).contains(&b));
                        assert_eq!(ref_gcd(a, b), 1);
                        let den_r: i64 =
                            right.strip_prefix("__/").expect("__/b").parse().expect("b");
                        assert_eq!(den_r, b);
                        assert_eq!(q.answer, Answer::Integer(w * b + a));
                    }
                    10 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_same_den", "mixed"]);
                        let (l, r) = q.prompt.split_once(" + ").expect("a/d + b/d");
                        let (a, d1) = parse_raw_fraction(l);
                        let (b, d2) = parse_raw_fraction(r);
                        assert_eq!(d1, d2);
                        assert!((2..=12).contains(&d1));
                        assert!(a < d1 && b < d1 && a + b >= d1);
                        assert_eq!(
                            q.answer,
                            Rat::new(a, d1).add(Rat::new(b, d2)).to_canonical_answer()
                        );
                    }
                    11 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_lcm"]);
                        if let Some((l, r)) = q.prompt.split_once(" + ") {
                            saw_add_in_11 = true;
                            let (a, d1) = parse_raw_fraction(l);
                            let (b, d2) = parse_raw_fraction(r);
                            assert!(d1 != d2 && (d1 % d2 == 0 || d2 % d1 == 0));
                            assert!(d1.max(d2) <= 12);
                            assert_eq!(
                                q.answer,
                                Rat::new(a, d1).add(Rat::new(b, d2)).to_canonical_answer()
                            );
                        } else if let Some((l, r)) = q.prompt.split_once(" − ") {
                            saw_sub_in_11 = true;
                            let (a, d1) = parse_raw_fraction(l);
                            let (b, d2) = parse_raw_fraction(r);
                            assert!(d1 != d2 && (d1 % d2 == 0 || d2 % d1 == 0));
                            assert!(d1.max(d2) <= 12);
                            assert_eq!(
                                q.answer,
                                Rat::new(a, d1).sub(Rat::new(b, d2)).to_canonical_answer()
                            );
                        } else {
                            panic!("Operador inesperado em fractions.11: '{}'", q.prompt);
                        }
                    }
                    12 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_lcm"]);
                        let (l, r) = q.prompt.split_once(" + ").expect("a/d1 + b/d2");
                        let (a, d1) = parse_raw_fraction(l);
                        let (b, d2) = parse_raw_fraction(r);
                        assert!((2..=10).contains(&d1) && (2..=10).contains(&d2));
                        assert!(d1 != d2 && d1 % d2 != 0 && d2 % d1 != 0);
                        assert_eq!(
                            q.answer,
                            Rat::new(a, d1).add(Rat::new(b, d2)).to_canonical_answer()
                        );
                    }
                    13 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_lcm"]);
                        let (l, r) = q.prompt.split_once(" − ").expect("a/d1 − b/d2");
                        let (a, d1) = parse_raw_fraction(l);
                        let (b, d2) = parse_raw_fraction(r);
                        assert!((2..=10).contains(&d1) && (2..=10).contains(&d2));
                        assert!(d1 != d2 && d1 % d2 != 0 && d2 % d1 != 0);
                        assert_eq!(
                            q.answer,
                            Rat::new(a, d1).sub(Rat::new(b, d2)).to_canonical_answer()
                        );
                    }
                    14 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_mul"]);
                        let (l, r) = q.prompt.split_once(" × ").expect("a/b × c/d");
                        let (a, b) = parse_raw_fraction(l);
                        let (c, d) = parse_raw_fraction(r);
                        assert!(a < b && c < d && (2..=9).contains(&b) && (2..=9).contains(&d));
                        assert_eq!(ref_gcd(a, b), 1);
                        assert_eq!(ref_gcd(c, d), 1);
                        assert_eq!(
                            q.answer,
                            Rat::new(a, b).mul(Rat::new(c, d)).to_canonical_answer()
                        );
                    }
                    15 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_mul"]);
                        let (l, r) = q.prompt.split_once(" × ").expect("n × a/b ou a/b × n");
                        let (n, a, b) = if l.contains('/') {
                            saw_int_right_in_15 = true;
                            let (a, b) = parse_raw_fraction(l);
                            let n: i64 = r.parse().expect("inteiro à direita");
                            (n, a, b)
                        } else {
                            saw_int_left_in_15 = true;
                            let n: i64 = l.parse().expect("inteiro à esquerda");
                            let (a, b) = parse_raw_fraction(r);
                            (n, a, b)
                        };
                        assert!((2..=9).contains(&n));
                        assert!(a < b && (2..=9).contains(&b) && ref_gcd(a, b) == 1);
                        assert_eq!(
                            q.answer,
                            Rat::new(n, 1).mul(Rat::new(a, b)).to_canonical_answer()
                        );
                    }
                    16 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["frac_div"]);
                        let (l, r) = q.prompt.split_once(" ÷ ").expect("a/b ÷ c/d");
                        let (a, b) = parse_raw_fraction(l);
                        let (c, d) = parse_raw_fraction(r);
                        assert!(a < b && c < d && b <= 9 && d <= 9);
                        assert_eq!(ref_gcd(a, b), 1);
                        assert_eq!(ref_gcd(c, d), 1);
                        assert_eq!(
                            q.answer,
                            Rat::new(a, b).div(Rat::new(c, d)).to_canonical_answer()
                        );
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

        if stage_num == 2 {
            assert!(
                saw_num_blank_in_02 && saw_den_blank_in_02,
                "fractions.02 deve ocultar numerador e denominador"
            );
        }
        if stage_num == 7 {
            assert!(
                saw_add_in_07 && saw_sub_in_07,
                "fractions.07 deve misturar + e −"
            );
        }
        if stage_num == 11 {
            assert!(
                saw_add_in_11 && saw_sub_in_11,
                "fractions.11 deve misturar + e −"
            );
        }
        if stage_num == 15 {
            assert!(
                saw_int_left_in_15 && saw_int_right_in_15,
                "fractions.15 deve alternar ordem n × a/b e a/b × n"
            );
        }
    }
}

#[test]
fn golden_snapshot_matches_engine_v3_fractions_output() {
    let mut stages = BTreeMap::new();
    for num in 1..=16_u8 {
        let stage = StageId::new(Track::Fractions, num).expect("fractions stage");
        let block = generate_block(&stage, GOLDEN_V3_SEED, BLOCK_SIZE).expect("fractions block");
        stages.insert(stage.to_string(), block);
    }

    let actual = GoldenSnapshot {
        engine_version: ENGINE_VERSION,
        seed: GOLDEN_V3_SEED,
        block_size: BLOCK_SIZE,
        stages,
    };

    let raw = include_str!("golden/engine_v3_fractions.json");
    let expected: GoldenSnapshot =
        serde_json::from_str(raw).expect("Golden snapshot v3 fractions JSON inválido");

    assert_eq!(expected.engine_version, 3);
    assert_eq!(expected.seed, GOLDEN_V3_SEED);
    assert_eq!(expected.stages.len(), 16);
    assert_eq!(
        actual, expected,
        "A saída da trilha fractions divergiu do snapshot golden v3 congelado!"
    );
}
