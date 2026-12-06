use crate::engine::generators::{sample_unique, select_from_pool, RawQuestion};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{Answer, QuestionLayout};
use crate::error::{CoreError, Result};

fn make_addition(a: i64, b: i64, tags: &[&str]) -> RawQuestion {
    RawQuestion {
        left: a,
        right: b,
        prompt: format!("{a} + {b}"),
        answer: Answer::Integer(a + b),
        error_tags: tags.iter().map(|t| (*t).to_string()).collect(),
        layout: QuestionLayout::Equation,
    }
}

fn has_any_carry_3d(a: i64, b: i64) -> bool {
    let units_carry = (a % 10) + (b % 10) >= 10;
    let tens_carry = ((a / 10) % 10) + ((b / 10) % 10) + i64::from(units_carry) >= 10;
    units_carry || tens_carry
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: a, b >= 1, a + b <= 5 (espaço único: 10 pares)
        1 => {
            let mut pool = Vec::with_capacity(10);
            for a in 1..=4 {
                for b in 1..=(5 - a) {
                    pool.push(make_addition(a, b, &[]));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 02: a, b >= 1, a + b <= 10 (espaço único: 45 pares)
        2 => {
            let mut pool = Vec::with_capacity(45);
            for a in 1..=9 {
                for b in 1..=(10 - a) {
                    pool.push(make_addition(a, b, &[]));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 03: a in 10..=19, b in 1..=9, sem passar da dezena (unidade(a) + b <= 9)
        3 => {
            let mut pool = Vec::with_capacity(45);
            for a in 10..=19 {
                let unit = a % 10;
                for b in 1..=9 {
                    if unit + b <= 9 {
                        pool.push(make_addition(a, b, &[]));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 04: a, b in 2..=9, a + b in 11..=18 (passa de 10) [carry]
        4 => {
            let mut pool = Vec::with_capacity(36);
            for a in 2..=9 {
                for b in 2..=9 {
                    let sum = a + b;
                    if (11..=18).contains(&sum) {
                        pool.push(make_addition(a, b, &["carry"]));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 05: a in 10..=89, b in 1..=9, sem "vai um"
        5 => {
            let mut pool = Vec::with_capacity(360);
            for a in 10..=89 {
                let unit = a % 10;
                for b in 1..=9 {
                    if unit + b <= 9 {
                        pool.push(make_addition(a, b, &[]));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 06: a in 10..=89, b in 1..=9, com "vai um" nas unidades, soma <= 99 [carry]
        6 => {
            let mut pool = Vec::with_capacity(360);
            for a in 10..=89 {
                let unit = a % 10;
                for b in 1..=9 {
                    if unit + b >= 10 && a + b <= 99 {
                        pool.push(make_addition(a, b, &["carry"]));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 07: a, b in 10..=89, sem "vai um" em nenhuma casa (espaço único: 1980 pares)
        7 => {
            let mut tens_pairs = Vec::with_capacity(36);
            for ta in 1..=8_i64 {
                for tb in 1..=(9 - ta) {
                    tens_pairs.push((ta, tb));
                }
            }
            let mut units_pairs = Vec::with_capacity(55);
            for ua in 0..=9_i64 {
                for ub in 0..=(9 - ua) {
                    units_pairs.push((ua, ub));
                }
            }
            Ok(sample_unique(
                |rng| {
                    let (ta, tb) = tens_pairs[rng.next_bounded(tens_pairs.len() as u64) as usize];
                    let (ua, ub) = units_pairs[rng.next_bounded(units_pairs.len() as u64) as usize];
                    make_addition(ta * 10 + ua, tb * 10 + ub, &[])
                },
                prng,
                n,
            ))
        }
        // 08: a, b in 10..=89, "vai um" nas unidades, soma <= 99 [carry] (espaço único: 1260 pares)
        8 => {
            let mut tens_pairs = Vec::with_capacity(28);
            for ta in 1..=8_i64 {
                for tb in 1..=(8 - ta) {
                    tens_pairs.push((ta, tb));
                }
            }
            let mut units_pairs = Vec::with_capacity(45);
            for ua in 1..=9_i64 {
                for ub in (10 - ua)..=9 {
                    units_pairs.push((ua, ub));
                }
            }
            Ok(sample_unique(
                |rng| {
                    let (ta, tb) = tens_pairs[rng.next_bounded(tens_pairs.len() as u64) as usize];
                    let (ua, ub) = units_pairs[rng.next_bounded(units_pairs.len() as u64) as usize];
                    make_addition(ta * 10 + ua, tb * 10 + ub, &["carry"])
                },
                prng,
                n,
            ))
        }
        // 09: a, b in 100..=899, soma <= 999, ao menos um "vai um" [carry]
        9 => Ok(sample_unique(
            |rng| loop {
                let a = rng.next_range_i64(100, 899);
                let b = rng.next_range_i64(100, 899);
                if a + b <= 999 && has_any_carry_3d(a, b) {
                    return make_addition(a, b, &["carry"]);
                }
            },
            prng,
            n,
        )),
        _ => Err(CoreError::Validation(format!(
            "Etapa de soma inexistente: addition.{stage_number:02}"
        ))),
    }
}
