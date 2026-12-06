use crate::engine::generators::{sample_unique, select_from_pool, RawQuestion, DIVIDE_SIGN};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{Answer, QuestionLayout};
use crate::error::{CoreError, Result};

fn make_exact_division(dividend: i64, divisor: i64, error_tags: Vec<String>) -> RawQuestion {
    RawQuestion {
        left: dividend,
        right: divisor,
        prompt: format!("{dividend} {DIVIDE_SIGN} {divisor}"),
        answer: Answer::Integer(dividend / divisor),
        error_tags,
        layout: QuestionLayout::Equation,
    }
}

fn make_remainder_division(dividend: i64, divisor: i64) -> RawQuestion {
    RawQuestion {
        left: dividend,
        right: divisor,
        prompt: format!("{dividend} {DIVIDE_SIGN} {divisor}"),
        answer: Answer::QuotientRemainder {
            quotient: dividend / divisor,
            remainder: dividend % divisor,
        },
        error_tags: vec!["remainder".to_string()],
        layout: QuestionLayout::Equation,
    }
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: divisão exata pela tabuada: (a * b) ÷ a, a in 2..=9, b in 1..=10 [times_table_<a>]
        1 => {
            let mut pool = Vec::with_capacity(80);
            for a in 2..=9_i64 {
                for b in 1..=10_i64 {
                    pool.push(make_exact_division(
                        a * b,
                        a,
                        vec![format!("times_table_{a}")],
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 02: exata, divisor 2..=9, quociente 10..=99, dividendo <= 999
        2 => {
            let mut pool = Vec::with_capacity(555);
            for divisor in 2..=9_i64 {
                for quotient in 10..=99_i64 {
                    let dividend = divisor * quotient;
                    if dividend <= 999 {
                        pool.push(make_exact_division(dividend, divisor, vec![]));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 03: com resto (resto != 0), divisor 2..=9, dividendo 10..=99 [remainder]
        3 => {
            let mut pool = Vec::with_capacity(600);
            for divisor in 2..=9_i64 {
                for dividend in 10..=99_i64 {
                    if dividend % divisor != 0 {
                        pool.push(make_remainder_division(dividend, divisor));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 04: exata, divisor 11..=99, quociente 2..=9
        4 => {
            let mut pool = Vec::with_capacity(712);
            for divisor in 11..=99_i64 {
                for quotient in 2..=9_i64 {
                    pool.push(make_exact_division(divisor * quotient, divisor, vec![]));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 05: com resto (resto != 0), divisor 11..=99, dividendo 100..=999, quociente >= 2 [remainder]
        5 => Ok(sample_unique(
            |rng| loop {
                let divisor = rng.next_range_i64(11, 99);
                let dividend = rng.next_range_i64(100, 999);
                if dividend >= 2 * divisor && dividend % divisor != 0 {
                    return make_remainder_division(dividend, divisor);
                }
            },
            prng,
            n,
        )),
        _ => Err(CoreError::Validation(format!(
            "Etapa de divisão inexistente: division.{stage_number:02}"
        ))),
    }
}
