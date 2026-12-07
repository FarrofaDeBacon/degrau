use degrau_core::engine::{
    check_answer, generate_block, Answer, Question, QuestionLayout, StageId, Track, ENGINE_VERSION,
};
use degrau_core::CoreError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const BLOCK_SIZE: usize = 20;

const MINUS_SIGN: &str = "\u{2212}";
const MULTIPLY_SIGN: &str = "\u{00D7}";
const DIVIDE_SIGN: &str = "\u{00F7}";

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct GoldenSnapshot {
    engine_version: u32,
    seed: u64,
    block_size: usize,
    stages: BTreeMap<String, Vec<Question>>,
}

/// Faz parse independente do prompt para validar formato estrito e recalcular resposta.
fn parse_prompt_strict(prompt: &str, expected_op: &str) -> (i64, i64) {
    assert!(
        !prompt.contains('='),
        "Prompt não pode conter '=': '{prompt}'"
    );
    assert_eq!(
        prompt,
        prompt.trim(),
        "Prompt não pode ter espaços extras nas extremidades: '{prompt}'"
    );

    let tokens: Vec<&str> = prompt.split(' ').collect();
    assert_eq!(
        tokens.len(),
        3,
        "Prompt deve ter exatamente 3 tokens ('a op b') sem espaços extras: '{prompt}'"
    );
    assert_eq!(
        tokens[1], expected_op,
        "Operador incorreto no prompt '{prompt}' (esperado '{expected_op}')"
    );

    let a: i64 = tokens[0]
        .parse()
        .unwrap_or_else(|_| panic!("Operando esquerdo inválido em '{prompt}'"));
    let b: i64 = tokens[2]
        .parse()
        .unwrap_or_else(|_| panic!("Operando direito inválido em '{prompt}'"));

    assert_ne!(a, 0, "Operando esquerdo não pode ser 0: '{prompt}'");
    assert_ne!(b, 0, "Operando direito não pode ser 0: '{prompt}'");
    (a, b)
}

fn validate_question_constraints(stage: &StageId, q: &Question) {
    assert_eq!(&q.stage_id, stage);
    assert!(
        check_answer(q, &q.answer.to_string()),
        "check_answer deve aceitar a própria resposta formatada em {stage}: {} -> {}",
        q.prompt,
        q.answer
    );

    match stage.track {
        Track::Addition => {
            let (a, b) = parse_prompt_strict(&q.prompt, "+");
            let sum = a + b;
            assert!(sum >= 1, "Resultado deve ser >= 1 em {stage}");
            assert_eq!(q.answer, Answer::Integer(sum));

            let u_carry = (a % 10) + (b % 10) >= 10;
            let t_carry = ((a / 10) % 10) + ((b / 10) % 10) + i64::from(u_carry) >= 10;

            match stage.number {
                1 => {
                    assert!(a >= 1 && b >= 1 && sum <= 5);
                    assert!(q.error_tags.is_empty());
                }
                2 => {
                    assert!(a >= 1 && b >= 1 && sum <= 10);
                    assert!(q.error_tags.is_empty());
                }
                3 => {
                    assert!((10..=19).contains(&a) && (1..=9).contains(&b));
                    assert!(!u_carry, "addition.03 não pode passar da dezena: {a} + {b}");
                    assert!(q.error_tags.is_empty());
                }
                4 => {
                    assert!((2..=9).contains(&a) && (2..=9).contains(&b));
                    assert!((11..=18).contains(&sum));
                    assert_eq!(q.error_tags, vec!["carry"]);
                }
                5 => {
                    assert!((10..=89).contains(&a) && (1..=9).contains(&b));
                    assert!(!u_carry, "addition.05 não pode ter vai um: {a} + {b}");
                    assert!(q.error_tags.is_empty());
                }
                6 => {
                    assert!((10..=89).contains(&a) && (1..=9).contains(&b));
                    assert!(u_carry, "addition.06 exige vai um nas unidades: {a} + {b}");
                    assert!(sum <= 99);
                    assert_eq!(q.error_tags, vec!["carry"]);
                }
                7 => {
                    assert!((10..=89).contains(&a) && (10..=89).contains(&b));
                    assert!(
                        !u_carry && !t_carry,
                        "addition.07 não pode ter vai um em nenhuma casa: {a} + {b}"
                    );
                    assert!(q.error_tags.is_empty());
                }
                8 => {
                    assert!((10..=89).contains(&a) && (10..=89).contains(&b));
                    assert!(u_carry, "addition.08 exige vai um nas unidades: {a} + {b}");
                    assert!(sum <= 99);
                    assert_eq!(q.error_tags, vec!["carry"]);
                }
                9 => {
                    assert!((100..=899).contains(&a) && (100..=899).contains(&b));
                    assert!(sum <= 999);
                    assert!(
                        u_carry || t_carry,
                        "addition.09 exige ao menos um vai um: {a} + {b}"
                    );
                    assert_eq!(q.error_tags, vec!["carry"]);
                }
                n => panic!("Etapa de soma inesperada: {n}"),
            }
        }
        Track::Subtraction => {
            let (a, b) = parse_prompt_strict(&q.prompt, MINUS_SIGN);
            assert!(a > b, "Subtração deve ter a > b sempre: {a} − {b}");
            let diff = a - b;
            assert!(diff >= 1, "Resultado da subtração deve ser >= 1: {a} − {b}");
            assert_eq!(q.answer, Answer::Integer(diff));

            let u_borrow = (a % 10) < (b % 10);
            let t_borrow = ((a / 10) % 10) < ((b / 10) % 10) + i64::from(u_borrow);

            match stage.number {
                1 => {
                    assert!(a <= 5 && b >= 1);
                    assert!(q.error_tags.is_empty());
                }
                2 => {
                    assert!(a <= 10 && b >= 1);
                    assert!(q.error_tags.is_empty());
                }
                3 => {
                    assert!((11..=19).contains(&a) && (1..=9).contains(&b));
                    assert!(!u_borrow, "subtraction.03 não pode emprestar: {a} − {b}");
                    assert!(q.error_tags.is_empty());
                }
                4 => {
                    assert!((11..=19).contains(&a) && (2..=9).contains(&b));
                    assert!(u_borrow, "subtraction.04 exige empresta: {a} − {b}");
                    assert_eq!(q.error_tags, vec!["borrow"]);
                }
                5 => {
                    assert!((10..=99).contains(&a) && (1..=9).contains(&b));
                    assert!(!u_borrow, "subtraction.05 não pode emprestar: {a} − {b}");
                    assert!(q.error_tags.is_empty());
                }
                6 => {
                    assert!((10..=99).contains(&a) && (1..=9).contains(&b));
                    assert!(u_borrow, "subtraction.06 exige empresta: {a} − {b}");
                    assert_eq!(q.error_tags, vec!["borrow"]);
                }
                7 => {
                    assert!((10..=99).contains(&a) && (10..=99).contains(&b));
                    assert!(
                        !u_borrow && !t_borrow,
                        "subtraction.07 não pode emprestar em nenhuma casa: {a} − {b}"
                    );
                    assert!(q.error_tags.is_empty());
                }
                8 => {
                    assert!((10..=99).contains(&a) && (10..=99).contains(&b));
                    assert!(
                        u_borrow,
                        "subtraction.08 exige empresta nas unidades: {a} − {b}"
                    );
                    assert_eq!(q.error_tags, vec!["borrow"]);
                }
                9 => {
                    assert!((100..=999).contains(&a) && (100..=999).contains(&b));
                    assert!(
                        u_borrow || t_borrow,
                        "subtraction.09 exige ao menos um empresta: {a} − {b}"
                    );
                    assert_eq!(q.error_tags, vec!["borrow"]);
                }
                n => panic!("Etapa de subtração inesperada: {n}"),
            }
        }
        Track::Multiplication => {
            let (a, b) = parse_prompt_strict(&q.prompt, MULTIPLY_SIGN);
            let prod = a * b;
            assert!(prod >= 1);
            assert_eq!(q.answer, Answer::Integer(prod));

            match stage.number {
                1..=4 => {
                    let tables: &[i64] = match stage.number {
                        1 => &[2, 5, 10],
                        2 => &[3, 4],
                        3 => &[6, 7],
                        4 => &[8, 9],
                        _ => unreachable!(),
                    };
                    let valid = (tables.contains(&a) && (1..=10).contains(&b))
                        || (tables.contains(&b) && (1..=10).contains(&a));
                    assert!(valid, "Fatores fora da faixa em {stage}: {a} × {b}");
                    assert!(!q.error_tags.is_empty());
                    for tag in &q.error_tags {
                        assert!(tag.starts_with("times_table_"));
                    }
                    if tables.contains(&a) {
                        assert!(q.error_tags.contains(&format!("times_table_{a}")));
                    }
                    if tables.contains(&b) {
                        assert!(q.error_tags.contains(&format!("times_table_{b}")));
                    }
                }
                5 => {
                    assert!((2..=9).contains(&a) && (2..=9).contains(&b));
                    assert!(q.error_tags.contains(&format!("times_table_{a}")));
                    assert!(q.error_tags.contains(&format!("times_table_{b}")));
                }
                6 => {
                    let valid = ((10..=99).contains(&a) && (2..=9).contains(&b))
                        || ((10..=99).contains(&b) && (2..=9).contains(&a));
                    assert!(
                        valid,
                        "Fatores fora da faixa em multiplication.06: {a} × {b}"
                    );
                    assert_eq!(q.error_tags, vec!["place_value"]);
                }
                7 => {
                    assert!((11..=99).contains(&a) && (11..=99).contains(&b));
                    assert_eq!(q.error_tags, vec!["place_value"]);
                }
                n => panic!("Etapa de multiplicação inesperada: {n}"),
            }
        }
        Track::Division => {
            let (dividend, divisor) = parse_prompt_strict(&q.prompt, DIVIDE_SIGN);
            let quotient = dividend / divisor;
            let remainder = dividend % divisor;
            assert!(quotient >= 1, "Quociente deve ser >= 1 em {stage}");

            match stage.number {
                1 => {
                    assert!((2..=9).contains(&divisor));
                    assert_eq!(remainder, 0);
                    assert!((1..=10).contains(&quotient));
                    assert_eq!(q.answer, Answer::Integer(quotient));
                    assert_eq!(q.error_tags, vec![format!("times_table_{divisor}")]);
                }
                2 => {
                    assert!((2..=9).contains(&divisor));
                    assert!((10..=99).contains(&quotient));
                    assert!(dividend <= 999);
                    assert_eq!(remainder, 0);
                    assert_eq!(q.answer, Answer::Integer(quotient));
                    assert!(q.error_tags.is_empty());
                }
                3 => {
                    assert!((2..=9).contains(&divisor));
                    assert!((10..=99).contains(&dividend));
                    assert_ne!(remainder, 0, "division.03 exige resto != 0");
                    assert!(remainder > 0 && remainder < divisor);
                    assert_eq!(
                        q.answer,
                        Answer::QuotientRemainder {
                            quotient,
                            remainder
                        }
                    );
                    assert_eq!(q.error_tags, vec!["remainder"]);
                }
                4 => {
                    assert!((11..=99).contains(&divisor));
                    assert!((2..=9).contains(&quotient));
                    assert_eq!(remainder, 0);
                    assert_eq!(q.answer, Answer::Integer(quotient));
                    assert!(q.error_tags.is_empty());
                }
                5 => {
                    assert!((11..=99).contains(&divisor));
                    assert!((100..=999).contains(&dividend));
                    assert!(quotient >= 2);
                    assert_ne!(remainder, 0, "division.05 exige resto != 0");
                    assert!(remainder > 0 && remainder < divisor);
                    assert_eq!(
                        q.answer,
                        Answer::QuotientRemainder {
                            quotient,
                            remainder
                        }
                    );
                    assert_eq!(q.error_tags, vec!["remainder"]);
                }
                n => panic!("Etapa de divisão inesperada: {n}"),
            }
        }
        Track::Factors => {
            fn ref_gcd(mut a: i64, mut b: i64) -> i64 {
                while b != 0 {
                    let r = a % b;
                    a = b;
                    b = r;
                }
                a.abs()
            }
            fn ref_lcm(a: i64, b: i64) -> i64 {
                (a / ref_gcd(a, b)) * b
            }

            let Answer::Integer(ans) = q.answer else {
                panic!("Trilha factors sempre tem resposta inteira: {:?}", q.answer);
            };
            assert!(ans > 1, "Resposta em factors nunca pode ser 0 ou 1: {ans}");

            match stage.number {
                1 | 2 => {
                    assert_eq!(q.layout, QuestionLayout::Blank);
                    assert_eq!(q.error_tags, vec!["multiples"]);
                    let parts: Vec<&str> = q.prompt.split(", ").collect();
                    assert_eq!(
                        parts.len(),
                        4,
                        "Sequência deve ter 4 termos: '{}'",
                        q.prompt
                    );
                    let blank_count = parts.iter().filter(|&&p| p == "__").count();
                    assert_eq!(
                        blank_count, 1,
                        "Deve haver exatamente 1 lacuna: '{}'",
                        q.prompt
                    );
                    if stage.number == 1 {
                        assert_eq!(parts[3], "__");
                    }
                    let mut values: [i64; 4] = [0; 4];
                    for (i, part) in parts.iter().enumerate() {
                        values[i] = if *part == "__" {
                            ans
                        } else {
                            part.parse::<i64>().expect("termo inteiro")
                        };
                        assert!(values[i] >= 2);
                    }
                    let step = values[1] - values[0];
                    assert_eq!(values[2] - values[1], step);
                    assert_eq!(values[3] - values[2], step);
                    if stage.number == 1 {
                        assert!((2..=9).contains(&step));
                    } else {
                        assert!((2..=12).contains(&step));
                    }
                    assert_eq!(values[0] % step, 0);
                    let k = values[0] / step;
                    assert!((1..=4).contains(&k));
                }
                3 | 4 | 7 => {
                    assert_eq!(q.layout, QuestionLayout::Equation);
                    assert_eq!(q.error_tags, vec!["lcm"]);
                    let inner = q
                        .prompt
                        .strip_prefix("MMC(")
                        .and_then(|s| s.strip_suffix(')'))
                        .unwrap_or_else(|| panic!("Formato MMC inválido: '{}'", q.prompt));
                    let nums: Vec<i64> = inner
                        .split(", ")
                        .map(|s| s.parse::<i64>().expect("operando MMC"))
                        .collect();
                    assert_eq!(nums.len(), 2);
                    let (x, y) = (nums[0], nums[1]);
                    assert!(x >= 2 && y >= 2 && x != y);
                    assert_eq!(ans, ref_lcm(x, y));
                }
                5 | 6 | 8 => {
                    assert_eq!(q.layout, QuestionLayout::Equation);
                    assert_eq!(q.error_tags, vec!["gcd"]);
                    let inner = q
                        .prompt
                        .strip_prefix("MDC(")
                        .and_then(|s| s.strip_suffix(')'))
                        .unwrap_or_else(|| panic!("Formato MDC inválido: '{}'", q.prompt));
                    let nums: Vec<i64> = inner
                        .split(", ")
                        .map(|s| s.parse::<i64>().expect("operando MDC"))
                        .collect();
                    assert_eq!(nums.len(), 2);
                    let (x, y) = (nums[0], nums[1]);
                    assert!(x >= 2 && y >= 2 && x != y);
                    assert_eq!(ans, ref_gcd(x, y));
                }
                n => panic!("Etapa de factors inesperada: {n}"),
            }
        }
        Track::Fractions => {
            // Validação matemática completa das 16 etapas de Frações está em
            // `crates/core/tests/phase10_fractions_engine_tests.rs`.
            assert!((1..=16).contains(&stage.number));
            assert!(!q.prompt.trim().is_empty());
            assert!(!q.error_tags.is_empty());
        }
        Track::Decimals => {
            // Validação matemática completa das 16 etapas de Decimais está em
            // `crates/core/tests/phase11_decimals_engine_tests.rs`.
            assert!((1..=16).contains(&stage.number));
            assert!(!q.prompt.trim().is_empty());
            assert!(!q.error_tags.is_empty());
        }
        Track::Percent => {
            // Validação matemática completa das 15 etapas de Porcentagem está em
            // `crates/core/tests/phase12_percent_engine_tests.rs`.
            assert!((1..=15).contains(&stage.number));
            assert!(!q.prompt.trim().is_empty());
            assert!(!q.error_tags.is_empty());
        }
        Track::Powers => {
            // Validação matemática completa das 12 etapas de Potências e Raízes está em
            // `crates/core/tests/phase13_powers_engine_tests.rs`.
            assert!((1..=12).contains(&stage.number));
            assert!(!q.prompt.trim().is_empty());
            assert!(!q.error_tags.is_empty());
        }
    }
}

fn small_space_size(stage: &StageId) -> Option<usize> {
    match (stage.track, stage.number) {
        (Track::Addition, 1) | (Track::Subtraction, 1) => Some(10),
        (Track::Percent, 3) => Some(12),
        (Track::Powers, 1) | (Track::Powers, 4) | (Track::Powers, 8) => Some(9),
        (Track::Powers, 2) | (Track::Powers, 9) => Some(12),
        (Track::Powers, 3) => Some(6),
        (Track::Powers, 5) => Some(5),
        _ => None,
    }
}

#[test]
fn all_97_stages_satisfy_constraints_across_1000_seeds() {
    let all_stages = StageId::all();
    assert_eq!(all_stages.len(), 97);

    for stage in &all_stages {
        for seed in 0..1000_u64 {
            let block = generate_block(stage, seed, BLOCK_SIZE)
                .unwrap_or_else(|e| panic!("Falha em {stage} seed {seed}: {e}"));
            assert_eq!(block.len(), BLOCK_SIZE);

            for q in &block {
                validate_question_constraints(stage, q);
            }

            if let Some(space_size) = small_space_size(stage) {
                // Cada rodada (bloco de `space_size`) deve conter questões únicas; nunca repetir consecutivas
                for (round_idx, chunk) in block.chunks(space_size).enumerate() {
                    let round_unique: HashSet<&str> =
                        chunk.iter().map(|q| q.prompt.as_str()).collect();
                    assert_eq!(
                        round_unique.len(),
                        chunk.len(),
                        "Rodada {} de {stage} (seed {seed}) deve ter {} questões únicas",
                        round_idx + 1,
                        chunk.len()
                    );
                }
                for pair in block.windows(2) {
                    assert_ne!(
                        pair[0].prompt, pair[1].prompt,
                        "Questão consecutiva repetida em {stage} (seed {seed}): {}",
                        pair[0].prompt
                    );
                }
            } else {
                let unique_prompts: HashSet<&str> =
                    block.iter().map(|q| q.prompt.as_str()).collect();
                assert_eq!(
                    unique_prompts.len(),
                    BLOCK_SIZE,
                    "Repetição indevida em {stage} (seed {seed})"
                );
            }
        }
    }
}

#[test]
fn determinism_and_variation_across_seeds() {
    for stage in StageId::all() {
        let a = generate_block(&stage, 42, BLOCK_SIZE).expect("seed 42");
        let b = generate_block(&stage, 42, BLOCK_SIZE).expect("seed 42 repeat");
        assert_eq!(a, b, "Determinismo falhou em {stage}");

        let c = generate_block(&stage, 43, BLOCK_SIZE).expect("seed 43");
        assert_ne!(a, c, "Seeds distintas devem variar a saída em {stage}");
    }
}

#[test]
fn multiplication_factor_order_varies_by_seed() {
    // Em multiplication.01..04 e 06, a ordem dos fatores deve variar entre seeds
    for (stage_num, expected_tables) in [
        (1_u8, &[2_i64, 5, 10][..]),
        (2, &[3, 4]),
        (3, &[6, 7]),
        (4, &[8, 9]),
    ] {
        let stage = StageId::new(Track::Multiplication, stage_num).expect("stage");
        let mut saw_table_left_only = false;
        let mut saw_table_right_only = false;

        for seed in 0..20_u64 {
            let block = generate_block(&stage, seed, BLOCK_SIZE).expect("block");
            for q in block {
                let (left, right) = parse_prompt_strict(&q.prompt, MULTIPLY_SIGN);
                let l_in = expected_tables.contains(&left);
                let r_in = expected_tables.contains(&right);
                if l_in && !r_in {
                    saw_table_left_only = true;
                }
                if r_in && !l_in {
                    saw_table_right_only = true;
                }
            }
        }
        assert!(
            saw_table_left_only && saw_table_right_only,
            "Ordem dos fatores deveria variar em multiplication.{stage_num:02}"
        );
    }

    let stage6 = StageId::new(Track::Multiplication, 6).expect("multiplication.06");
    let mut saw_two_digit_first = false;
    let mut saw_one_digit_first = false;

    for seed in 0..20_u64 {
        let block = generate_block(&stage6, seed, BLOCK_SIZE).expect("block");
        for q in block {
            let (left, right) = parse_prompt_strict(&q.prompt, MULTIPLY_SIGN);
            if left >= 10 && right < 10 {
                saw_two_digit_first = true;
            }
            if left < 10 && right >= 10 {
                saw_one_digit_first = true;
            }
        }
    }

    assert!(saw_two_digit_first, "Deveria gerar 2 dígitos × 1 dígito");
    assert!(saw_one_digit_first, "Deveria gerar 1 dígito × 2 dígitos");
}

#[test]
fn edge_cases_zero_count_and_invalid_stage() {
    let valid = StageId::new(Track::Addition, 1).expect("addition.01");
    let empty = generate_block(&valid, 99, 0).expect("n=0 válido");
    assert!(empty.is_empty());

    for invalid in [
        StageId {
            track: Track::Addition,
            number: 0,
        },
        StageId {
            track: Track::Addition,
            number: 10,
        },
        StageId {
            track: Track::Subtraction,
            number: 10,
        },
        StageId {
            track: Track::Multiplication,
            number: 8,
        },
        StageId {
            track: Track::Division,
            number: 6,
        },
        StageId {
            track: Track::Factors,
            number: 9,
        },
        StageId {
            track: Track::Fractions,
            number: 17,
        },
        StageId {
            track: Track::Decimals,
            number: 17,
        },
        StageId {
            track: Track::Percent,
            number: 16,
        },
        StageId {
            track: Track::Powers,
            number: 13,
        },
    ] {
        let err = generate_block(&invalid, 1, 20);
        assert!(
            matches!(err, Err(CoreError::Validation(_))),
            "Etapa inexistente {invalid} deveria retornar CoreError::Validation"
        );
    }
}

#[test]
fn golden_snapshot_matches_frozen_engine_v1_output() {
    let raw = include_str!("golden/engine_v1_blocks.json");
    let expected: GoldenSnapshot =
        serde_json::from_str(raw).expect("Golden snapshot JSON inválido");

    assert_eq!(
        expected.engine_version, 1,
        "Snapshot v1 congelado deve permanecer em v1"
    );
    assert_eq!(
        ENGINE_VERSION, 6,
        "ENGINE_VERSION atual deve ser 6 (ADR-0014)"
    );
    assert_eq!(
        expected.stages.len(),
        30,
        "Snapshot v1 congelado deve ter 30 etapas"
    );

    for (stage_key, expected_block) in &expected.stages {
        let stage: StageId = stage_key.parse().expect("StageId válido no snapshot v1");
        let actual_block =
            generate_block(&stage, expected.seed, expected.block_size).expect("golden block");
        assert_eq!(
            &actual_block, expected_block,
            "A saída da etapa v1 '{stage}' divergiu do snapshot golden congelado! Etapas v1 devem permanecer bit-a-bit idênticas."
        );
    }
}
