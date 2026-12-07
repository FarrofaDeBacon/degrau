use crate::engine::generators::factors::gcd;
use crate::engine::generators::{
    sample_unique, select_from_pool, RawQuestion, MINUS_SIGN, MULTIPLY_SIGN,
};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{canonical, canonical_decimal, Answer, QuestionLayout};
use crate::error::{CoreError, Result};

fn make_raw(
    left: i64,
    right: i64,
    prompt: String,
    answer: Answer,
    tag: &str,
    layout: QuestionLayout,
) -> RawQuestion {
    RawQuestion {
        left,
        right,
        prompt,
        answer,
        error_tags: vec![tag.to_string()],
        layout,
    }
}

fn canonical_decimal_checked(units: i64, scale: u8) -> Answer {
    canonical_decimal(units, scale).unwrap_or(Answer::Integer(units))
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: porcentagem -> decimal: p in 1..=99; prompt "p%"; decimal canônico
        1 => {
            let mut pool = Vec::with_capacity(99);
            for p in 1..=99_i64 {
                let ans = canonical_decimal(p, 2)?;
                pool.push(make_raw(
                    p,
                    100,
                    format!("{p}%"),
                    ans,
                    "percent_convert",
                    QuestionLayout::Equation,
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 02: decimal -> porcentagem: d = p/100 (p in 1..=99); prompt "d = __%"; integer p; blank
        2 => {
            let mut pool = Vec::with_capacity(99);
            for p in 1..=99_i64 {
                let dec_prompt = canonical_decimal(p, 2)?.to_string();
                pool.push(make_raw(
                    p,
                    100,
                    format!("{dec_prompt} = __%"),
                    Answer::Integer(p),
                    "percent_convert",
                    QuestionLayout::Blank,
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 03: porcentagem -> fração irredutível: p in {5,10,15,20,25,30,40,50,60,75,80,90}; "p%"
        3 => {
            const PERCENTS: [i64; 12] = [5, 10, 15, 20, 25, 30, 40, 50, 60, 75, 80, 90];
            let mut pool = Vec::with_capacity(PERCENTS.len());
            for p in PERCENTS {
                let ans = canonical(p, 100)?;
                pool.push(make_raw(
                    p,
                    100,
                    format!("{p}%"),
                    ans,
                    "percent_convert",
                    QuestionLayout::Equation,
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 04: fração -> porcentagem: "n/d = __%", d in {2,4,5,10,20,25,50}, n in 1..d, gcd(n,d)=1
        4 => {
            const DENS: [i64; 7] = [2, 4, 5, 10, 20, 25, 50];
            let mut pool = Vec::with_capacity(59);
            for d in DENS {
                for num in 1..d {
                    if gcd(num, d) == 1 {
                        let pct = (100 * num) / d;
                        pool.push(make_raw(
                            num,
                            d,
                            format!("{num}/{d} = __%"),
                            Answer::Integer(pct),
                            "percent_convert",
                            QuestionLayout::Blank,
                        ));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 05: p in {10, 50}, n múltiplo de 10 em 10..=500; "p% × n"; integer
        5 => {
            const PERCENTS: [i64; 2] = [10, 50];
            let mut pool = Vec::with_capacity(100);
            for p in PERCENTS {
                for k in 1..=50_i64 {
                    let val = k * 10;
                    pool.push(make_raw(
                        p,
                        val,
                        format!("{p}% {MULTIPLY_SIGN} {val}"),
                        Answer::Integer((val * p) / 100),
                        "percent_of",
                        QuestionLayout::Equation,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 06: p in {25, 75}, n múltiplo de 4 em 4..=400; "p% × n"; integer
        6 => {
            const PERCENTS: [i64; 2] = [25, 75];
            let mut pool = Vec::with_capacity(200);
            for p in PERCENTS {
                for k in 1..=100_i64 {
                    let val = k * 4;
                    pool.push(make_raw(
                        p,
                        val,
                        format!("{p}% {MULTIPLY_SIGN} {val}"),
                        Answer::Integer((val * p) / 100),
                        "percent_of",
                        QuestionLayout::Equation,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 07: p in {20, 30, 40, 60, 70, 80, 90}, n múltiplo de 10 em 10..=500; "p% × n"; integer
        7 => {
            const PERCENTS: [i64; 7] = [20, 30, 40, 60, 70, 80, 90];
            let mut pool = Vec::with_capacity(350);
            for p in PERCENTS {
                for k in 1..=50_i64 {
                    let val = k * 10;
                    pool.push(make_raw(
                        p,
                        val,
                        format!("{p}% {MULTIPLY_SIGN} {val}"),
                        Answer::Integer((val * p) / 100),
                        "percent_of",
                        QuestionLayout::Equation,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 08: p in {5, 15, 35, 45, 65, 85, 95}, n múltiplo de 20 em 20..=400; "p% × n"; integer
        8 => {
            const PERCENTS: [i64; 7] = [5, 15, 35, 45, 65, 85, 95];
            let mut pool = Vec::with_capacity(140);
            for p in PERCENTS {
                for k in 1..=20_i64 {
                    let val = k * 20;
                    pool.push(make_raw(
                        p,
                        val,
                        format!("{p}% {MULTIPLY_SIGN} {val}"),
                        Answer::Integer((val * p) / 100),
                        "percent_of",
                        QuestionLayout::Equation,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 09: p in 1..=99 \ {10, 25, 50, 75}, n in 10..=1000 tal que 100 | n*p; integer
        9 => {
            let allowed_p: Vec<i64> = (1..=99_i64)
                .filter(|p| !matches!(p, 10 | 25 | 50 | 75))
                .collect();
            Ok(sample_unique(
                |rng| {
                    let p = allowed_p[rng.next_bounded(allowed_p.len() as u64) as usize];
                    let step = 100 / gcd(p, 100);
                    let min_k = (10 + step - 1) / step;
                    let max_k = 1000 / step;
                    let val = rng.next_range_i64(min_k, max_k) * step;
                    make_raw(
                        p,
                        val,
                        format!("{p}% {MULTIPLY_SIGN} {val}"),
                        Answer::Integer((val * p) / 100),
                        "percent_of",
                        QuestionLayout::Equation,
                    )
                },
                prng,
                n,
            ))
        }
        // 10: p in 1..=99 \ {10, 25, 50, 75}, n múltiplo de 10 em 10..=500 com 100 ∤ n*p; decimal (1 casa)
        10 => {
            // Para n = 10*k, 100 ∤ (10*k*p) <=> 10 ∤ (k*p), exigindo p % 10 != 0.
            let allowed_p: Vec<i64> = (1..=99_i64)
                .filter(|p| !matches!(p, 10 | 25 | 50 | 75) && p % 10 != 0)
                .collect();
            Ok(sample_unique(
                |rng| {
                    let p = allowed_p[rng.next_bounded(allowed_p.len() as u64) as usize];
                    let k = loop {
                        let candidate = rng.next_range_i64(1, 50);
                        if (candidate * p) % 10 != 0 {
                            break candidate;
                        }
                    };
                    let val = k * 10;
                    make_raw(
                        p,
                        val,
                        format!("{p}% {MULTIPLY_SIGN} {val}"),
                        canonical_decimal_checked(k * p, 1),
                        "percent_of",
                        QuestionLayout::Equation,
                    )
                },
                prng,
                n,
            ))
        }
        // 11: taxa: "a/b = __%", 1 <= a < b, b in {20,25,40,50,80,100,200}, b | 100*a, gcd(a,b) qualquer
        11 => {
            const DENS: [i64; 7] = [20, 25, 40, 50, 80, 100, 200];
            Ok(sample_unique(
                |rng| {
                    let b = DENS[rng.next_bounded(DENS.len() as u64) as usize];
                    let step = b / gcd(100, b);
                    let max_k = (b / step) - 1;
                    let a = rng.next_range_i64(1, max_k) * step;
                    let pct = (100 * a) / b;
                    make_raw(
                        a,
                        b,
                        format!("{a}/{b} = __%"),
                        Answer::Integer(pct),
                        "percent_rate",
                        QuestionLayout::Blank,
                    )
                },
                prng,
                n,
            ))
        }
        // 12: acréscimo: p in {10, 20, 25, 50}, n in 20..=400 com 100 | n*p; "n + p%"; integer
        12 => {
            const PERCENTS: [i64; 4] = [10, 20, 25, 50];
            Ok(sample_unique(
                |rng| {
                    let p = PERCENTS[rng.next_bounded(PERCENTS.len() as u64) as usize];
                    let step = 100 / gcd(p, 100);
                    let min_k = (20 + step - 1) / step;
                    let max_k = 400 / step;
                    let val = rng.next_range_i64(min_k, max_k) * step;
                    let ans = val + (val * p) / 100;
                    make_raw(
                        val,
                        p,
                        format!("{val} + {p}%"),
                        Answer::Integer(ans),
                        "percent_change",
                        QuestionLayout::Equation,
                    )
                },
                prng,
                n,
            ))
        }
        // 13: desconto: mesmas faixas de 12; "n − p%"; integer
        13 => {
            const PERCENTS: [i64; 4] = [10, 20, 25, 50];
            Ok(sample_unique(
                |rng| {
                    let p = PERCENTS[rng.next_bounded(PERCENTS.len() as u64) as usize];
                    let step = 100 / gcd(p, 100);
                    let min_k = (20 + step - 1) / step;
                    let max_k = 400 / step;
                    let val = rng.next_range_i64(min_k, max_k) * step;
                    let ans = val - (val * p) / 100;
                    make_raw(
                        val,
                        p,
                        format!("{val} {MINUS_SIGN} {p}%"),
                        Answer::Integer(ans),
                        "percent_change",
                        QuestionLayout::Equation,
                    )
                },
                prng,
                n,
            ))
        }
        // 14: acréscimo ou desconto (aleatório por seed), p in 1..=50 \ {10,20,25,50}, n mult de 10 em 10..=500
        14 => {
            let allowed_p: Vec<i64> = (1..=50_i64)
                .filter(|p| !matches!(p, 10 | 20 | 25 | 50))
                .collect();
            Ok(sample_unique(
                |rng| {
                    let is_add = rng.next_bounded(2) == 0;
                    let p = allowed_p[rng.next_bounded(allowed_p.len() as u64) as usize];
                    let k = rng.next_range_i64(1, 50);
                    let val = k * 10;
                    let delta_tenths = k * p;
                    let (signed_key, prompt, total_tenths) = if is_add {
                        (val, format!("{val} + {p}%"), val * 10 + delta_tenths)
                    } else {
                        (
                            -val,
                            format!("{val} {MINUS_SIGN} {p}%"),
                            val * 10 - delta_tenths,
                        )
                    };
                    make_raw(
                        signed_key,
                        p,
                        prompt,
                        canonical_decimal_checked(total_tenths, 1),
                        "percent_change",
                        QuestionLayout::Equation,
                    )
                },
                prng,
                n,
            ))
        }
        // 15: inverso: p in {10, 20, 25, 50, 75}, T in 20..=400 com 100 | T*p, r = T*p/100; "p% × __ = r"
        15 => {
            const PERCENTS_STEPS: [(i64, i64); 5] = [(10, 10), (20, 5), (25, 4), (50, 2), (75, 4)];
            Ok(sample_unique(
                |rng| {
                    let (p, step) =
                        PERCENTS_STEPS[rng.next_bounded(PERCENTS_STEPS.len() as u64) as usize];
                    let min_k = (20 + step - 1) / step;
                    let max_k = 400 / step;
                    let total = rng.next_range_i64(min_k, max_k) * step;
                    let part = (total * p) / 100;
                    make_raw(
                        p,
                        total,
                        format!("{p}% {MULTIPLY_SIGN} __ = {part}"),
                        Answer::Integer(total),
                        "percent_inverse",
                        QuestionLayout::Blank,
                    )
                },
                prng,
                n,
            ))
        }
        _ => Err(CoreError::Validation(format!(
            "Etapa inexistente para porcentagem: percent.{stage_number:02}"
        ))),
    }
}
