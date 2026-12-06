use crate::engine::generators::{sample_unique, select_from_pool, RawQuestion, MINUS_SIGN};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{Answer, QuestionLayout};
use crate::error::{CoreError, Result};

fn make_subtraction(a: i64, b: i64, tags: &[&str]) -> RawQuestion {
    RawQuestion {
        left: a,
        right: b,
        prompt: format!("{a} {MINUS_SIGN} {b}"),
        answer: Answer::Integer(a - b),
        error_tags: tags.iter().map(|t| (*t).to_string()).collect(),
        layout: QuestionLayout::Equation,
    }
}

fn has_any_borrow_3d(a: i64, b: i64) -> bool {
    let units_borrow = (a % 10) < (b % 10);
    let tens_borrow = ((a / 10) % 10) < ((b / 10) % 10) + i64::from(units_borrow);
    units_borrow || tens_borrow
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: a > b, a <= 5, b >= 1 (espaço único: 10 pares)
        1 => {
            let mut pool = Vec::with_capacity(10);
            for a in 2..=5 {
                for b in 1..a {
                    pool.push(make_subtraction(a, b, &[]));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 02: a > b, a <= 10, b >= 1 (espaço único: 45 pares)
        2 => {
            let mut pool = Vec::with_capacity(45);
            for a in 2..=10 {
                for b in 1..a {
                    pool.push(make_subtraction(a, b, &[]));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 03: a in 11..=19, b in 1..=9, sem empresta (unidade(a) >= b)
        3 => {
            let mut pool = Vec::with_capacity(45);
            for a in 11..=19 {
                let unit = a % 10;
                for b in 1..=unit {
                    pool.push(make_subtraction(a, b, &[]));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 04: a in 11..=19, b in 2..=9, com empresta (unidade(a) < b) [borrow]
        4 => {
            let mut pool = Vec::with_capacity(36);
            for a in 11..=19 {
                let unit = a % 10;
                for b in 2..=9 {
                    if unit < b {
                        pool.push(make_subtraction(a, b, &["borrow"]));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 05: a in 10..=99, b in 1..=9, sem empresta
        5 => {
            let mut pool = Vec::with_capacity(405);
            for a in 10..=99 {
                let unit = a % 10;
                for b in 1..=9 {
                    if unit >= b {
                        pool.push(make_subtraction(a, b, &[]));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 06: a in 10..=99, b in 1..=9, com empresta [borrow]
        6 => {
            let mut pool = Vec::with_capacity(405);
            for a in 10..=99 {
                let unit = a % 10;
                for b in 1..=9 {
                    if unit < b {
                        pool.push(make_subtraction(a, b, &["borrow"]));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 07: a, b in 10..=99, a > b, sem empresta em nenhuma casa
        7 => Ok(sample_unique(
            |rng| loop {
                let a = rng.next_range_i64(10, 99);
                let b = rng.next_range_i64(10, 99);
                if a > b && (a % 10) >= (b % 10) && (a / 10) >= (b / 10) {
                    return make_subtraction(a, b, &[]);
                }
            },
            prng,
            n,
        )),
        // 08: a, b in 10..=99, a > b, empresta nas unidades [borrow] (espaço único: 1620 pares)
        8 => {
            let mut tens_pairs = Vec::with_capacity(36);
            for ta in 2..=9_i64 {
                for tb in 1..ta {
                    tens_pairs.push((ta, tb));
                }
            }
            let mut units_pairs = Vec::with_capacity(45);
            for ua in 0..=8_i64 {
                for ub in (ua + 1)..=9 {
                    units_pairs.push((ua, ub));
                }
            }
            Ok(sample_unique(
                |rng| {
                    let (ta, tb) = tens_pairs[rng.next_bounded(tens_pairs.len() as u64) as usize];
                    let (ua, ub) = units_pairs[rng.next_bounded(units_pairs.len() as u64) as usize];
                    make_subtraction(ta * 10 + ua, tb * 10 + ub, &["borrow"])
                },
                prng,
                n,
            ))
        }
        // 09: a, b in 100..=999, a > b, ao menos um empresta [borrow]
        9 => Ok(sample_unique(
            |rng| loop {
                let a = rng.next_range_i64(101, 999);
                let b = rng.next_range_i64(100, 998);
                if a > b && has_any_borrow_3d(a, b) {
                    return make_subtraction(a, b, &["borrow"]);
                }
            },
            prng,
            n,
        )),
        _ => Err(CoreError::Validation(format!(
            "Etapa de subtração inexistente: subtraction.{stage_number:02}"
        ))),
    }
}
