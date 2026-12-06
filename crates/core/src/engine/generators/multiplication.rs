use crate::engine::generators::{sample_unique, select_from_pool, RawQuestion, MULTIPLY_SIGN};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{Answer, QuestionLayout};
use crate::error::{CoreError, Result};
use std::collections::BTreeSet;

fn make_multiplication(left: i64, right: i64, error_tags: Vec<String>) -> RawQuestion {
    RawQuestion {
        left,
        right,
        prompt: format!("{left} {MULTIPLY_SIGN} {right}"),
        answer: Answer::Integer(left * right),
        error_tags,
        layout: QuestionLayout::Equation,
    }
}

fn build_table_pool(tables: &[i64]) -> Vec<RawQuestion> {
    let mut seen_pairs: BTreeSet<(i64, i64)> = BTreeSet::new();
    for &t in tables {
        for other in 1..=10_i64 {
            seen_pairs.insert((t, other));
            seen_pairs.insert((other, t));
        }
    }

    let mut pool = Vec::with_capacity(seen_pairs.len());
    for (left, right) in seen_pairs {
        let mut tag_factors: BTreeSet<i64> = BTreeSet::new();
        if tables.contains(&left) {
            tag_factors.insert(left);
        }
        if tables.contains(&right) {
            tag_factors.insert(right);
        }
        let error_tags = tag_factors
            .into_iter()
            .map(|f| format!("times_table_{f}"))
            .collect();
        pool.push(make_multiplication(left, right, error_tags));
    }
    pool
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: tabuada in {2, 5, 10}, outro fator 1..=10
        1 => Ok(select_from_pool(build_table_pool(&[2, 5, 10]), prng, n)),
        // 02: tabuada in {3, 4}, outro fator 1..=10
        2 => Ok(select_from_pool(build_table_pool(&[3, 4]), prng, n)),
        // 03: tabuada in {6, 7}, outro fator 1..=10
        3 => Ok(select_from_pool(build_table_pool(&[6, 7]), prng, n)),
        // 04: tabuada in {8, 9}, outro fator 1..=10
        4 => Ok(select_from_pool(build_table_pool(&[8, 9]), prng, n)),
        // 05: ambos fatores 2..=9 (tags times_table_ para cada fator)
        5 => {
            let mut pool = Vec::with_capacity(64);
            for left in 2..=9_i64 {
                for right in 2..=9_i64 {
                    let mut tag_factors = BTreeSet::new();
                    tag_factors.insert(left);
                    tag_factors.insert(right);
                    let error_tags = tag_factors
                        .into_iter()
                        .map(|f| format!("times_table_{f}"))
                        .collect();
                    pool.push(make_multiplication(left, right, error_tags));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 06: a in 10..=99, b in 2..=9, ordem varia por seed [place_value]
        6 => Ok(sample_unique(
            |rng| {
                let a = rng.next_range_i64(10, 99);
                let b = rng.next_range_i64(2, 9);
                let (left, right) = if rng.next_bool() { (b, a) } else { (a, b) };
                make_multiplication(left, right, vec!["place_value".to_string()])
            },
            prng,
            n,
        )),
        // 07: a, b in 11..=99 [place_value]
        7 => Ok(sample_unique(
            |rng| {
                let a = rng.next_range_i64(11, 99);
                let b = rng.next_range_i64(11, 99);
                make_multiplication(a, b, vec!["place_value".to_string()])
            },
            prng,
            n,
        )),
        _ => Err(CoreError::Validation(format!(
            "Etapa de multiplicação inexistente: multiplication.{stage_number:02}"
        ))),
    }
}
