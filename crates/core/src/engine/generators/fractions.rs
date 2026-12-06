use crate::engine::generators::factors::gcd;
use crate::engine::generators::{
    select_from_pool, RawQuestion, DIVIDE_SIGN, MINUS_SIGN, MULTIPLY_SIGN,
};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{canonical, Answer, QuestionLayout};
use crate::error::{CoreError, Result};

fn irreducible_proper_fractions(min_den: i64, max_den: i64) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for d in min_den..=max_den {
        for n in 1..d {
            if gcd(n, d) == 1 {
                out.push((n, d));
            }
        }
    }
    out
}

fn make_raw(
    left: i64,
    right: i64,
    prompt: String,
    answer: Answer,
    tags: &[&str],
    layout: QuestionLayout,
) -> RawQuestion {
    RawQuestion {
        left,
        right,
        prompt,
        answer,
        error_tags: tags.iter().map(|t| (*t).to_string()).collect(),
        layout,
    }
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: equivalentes, numerador oculto: b in 2..=6, a in 1..b-1 irredutível, k in 2..=5
        1 => {
            let mut pool = Vec::new();
            for (a, b) in irreducible_proper_fractions(2, 6) {
                for k in 2..=5_i64 {
                    pool.push(make_raw(
                        a * 100 + b,
                        k,
                        format!("{a}/{b} = __/{}", b * k),
                        Answer::Integer(a * k),
                        &["equiv"],
                        QuestionLayout::Blank,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 02: equivalentes, numerador OU denominador oculto: b in 2..=9, a irredutível, k in 2..=6
        2 => {
            let mut pool = Vec::new();
            for (a, b) in irreducible_proper_fractions(2, 9) {
                for k in 2..=6_i64 {
                    pool.push(make_raw(
                        a * 100 + b,
                        k * 2,
                        format!("{a}/{b} = __/{}", b * k),
                        Answer::Integer(a * k),
                        &["equiv"],
                        QuestionLayout::Blank,
                    ));
                    pool.push(make_raw(
                        a * 100 + b,
                        k * 2 + 1,
                        format!("{a}/{b} = {}/__", a * k),
                        Answer::Integer(b * k),
                        &["equiv"],
                        QuestionLayout::Blank,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 03: simplificar: (p*g)/(q*g) com p/q irredutível própria, q in 2..=9, g in {2, 3}
        3 => {
            let mut pool = Vec::new();
            for (p, q) in irreducible_proper_fractions(2, 9) {
                for g in [2_i64, 3] {
                    pool.push(make_raw(
                        p * g,
                        q * g,
                        format!("{}/{}", p * g, q * g),
                        Answer::Fraction {
                            numerator: p,
                            denominator: q,
                        },
                        &["simplify"],
                        QuestionLayout::Equation,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 04: simplificar: q in 2..=12, g in 2..=10, d = q*g <= 60
        4 => {
            let mut pool = Vec::new();
            for (p, q) in irreducible_proper_fractions(2, 12) {
                for g in 2..=10_i64 {
                    let d = q * g;
                    if d <= 60 {
                        pool.push(make_raw(
                            p * g,
                            d,
                            format!("{}/{}", p * g, d),
                            Answer::Fraction {
                                numerator: p,
                                denominator: q,
                            },
                            &["simplify"],
                            QuestionLayout::Equation,
                        ));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 05: soma, mesmo denominador d in 3..=12: a,b >= 1, a+b <= d-1, mdc(a+b, d) = 1
        5 => {
            let mut pool = Vec::new();
            for d in 3..=12_i64 {
                for a in 1..d {
                    for b in 1..(d - a) {
                        let sum = a + b;
                        if gcd(sum, d) == 1 {
                            pool.push(make_raw(
                                a * 100 + d,
                                b * 100 + d,
                                format!("{a}/{d} + {b}/{d}"),
                                Answer::Fraction {
                                    numerator: sum,
                                    denominator: d,
                                },
                                &["frac_same_den"],
                                QuestionLayout::Equation,
                            ));
                        }
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 06: subtração, mesmo denominador d in 3..=12: a > b >= 1, a <= d-1, mdc(a-b, d) = 1
        6 => {
            let mut pool = Vec::new();
            for d in 3..=12_i64 {
                for a in 2..d {
                    for b in 1..a {
                        let diff = a - b;
                        if gcd(diff, d) == 1 {
                            pool.push(make_raw(
                                a * 100 + d,
                                b * 100 + d,
                                format!("{a}/{d} {MINUS_SIGN} {b}/{d}"),
                                Answer::Fraction {
                                    numerator: diff,
                                    denominator: d,
                                },
                                &["frac_same_den"],
                                QuestionLayout::Equation,
                            ));
                        }
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 07: soma ou subtração, mesmo denominador d in 4..=12, resultado próprio que EXIGE simplificar
        7 => {
            let mut pool = Vec::new();
            for d in 4..=12_i64 {
                for a in 1..d {
                    for b in 1..d {
                        let sum = a + b;
                        if sum < d && gcd(sum, d) > 1 {
                            let ans = canonical(sum, d)?;
                            pool.push(make_raw(
                                a * 100 + d,
                                b * 100 + d,
                                format!("{a}/{d} + {b}/{d}"),
                                ans,
                                &["frac_same_den", "simplify"],
                                QuestionLayout::Equation,
                            ));
                        }
                        if a > b {
                            let diff = a - b;
                            if diff < d && gcd(diff, d) > 1 {
                                let ans = canonical(diff, d)?;
                                pool.push(make_raw(
                                    a * 100 + d,
                                    -(b * 100 + d),
                                    format!("{a}/{d} {MINUS_SIGN} {b}/{d}"),
                                    ans,
                                    &["frac_same_den", "simplify"],
                                    QuestionLayout::Equation,
                                ));
                            }
                        }
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 08: imprópria para misto: d in 2..=9, n > d, d ∤ n, n <= 60, (n mod d)/d irredutível
        8 => {
            let mut pool = Vec::new();
            for d in 2..=9_i64 {
                for num in (d + 1)..=60_i64 {
                    let rem = num % d;
                    if rem != 0 && gcd(rem, d) == 1 {
                        let ans = canonical(num, d)?;
                        pool.push(make_raw(
                            num,
                            d,
                            format!("{num}/{d}"),
                            ans,
                            &["mixed"],
                            QuestionLayout::Equation,
                        ));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 09: misto para imprópria: w in 1..=9, r/d própria irredutível, d in 2..=9
        9 => {
            let mut pool = Vec::new();
            for (r, d) in irreducible_proper_fractions(2, 9) {
                for w in 1..=9_i64 {
                    pool.push(make_raw(
                        w * 100 + r,
                        d,
                        format!("{w} {r}/{d} = __/{d}"),
                        Answer::Integer(w * d + r),
                        &["mixed"],
                        QuestionLayout::Blank,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 10: soma, mesmo denominador d in 2..=12, operandos próprios com a+b >= d (misto ou inteiro)
        10 => {
            let mut pool = Vec::new();
            for d in 2..=12_i64 {
                for a in 1..d {
                    for b in 1..d {
                        if a + b >= d {
                            let ans = canonical(a + b, d)?;
                            pool.push(make_raw(
                                a * 100 + d,
                                b * 100 + d,
                                format!("{a}/{d} + {b}/{d}"),
                                ans,
                                &["frac_same_den", "mixed"],
                                QuestionLayout::Equation,
                            ));
                        }
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 11: soma ou subtração, d1 in 2..=6 e d2 = d1*m (m in 2..=4, d2 <= 12), operandos próprios positivos, resultado > 0
        11 => {
            let mut pool = Vec::new();
            for d1 in 2..=6_i64 {
                for m in 2..=4_i64 {
                    let d2 = d1 * m;
                    if d2 > 12 {
                        continue;
                    }
                    for (dl, dr) in [(d1, d2), (d2, d1)] {
                        for a in 1..dl {
                            if gcd(a, dl) != 1 {
                                continue;
                            }
                            for b in 1..dr {
                                if gcd(b, dr) != 1 {
                                    continue;
                                }
                                let num_add = a * dr + b * dl;
                                let den = dl * dr;
                                pool.push(make_raw(
                                    a * 100 + dl,
                                    b * 100 + dr,
                                    format!("{a}/{dl} + {b}/{dr}"),
                                    canonical(num_add, den)?,
                                    &["frac_lcm"],
                                    QuestionLayout::Equation,
                                ));
                                let num_sub = a * dr - b * dl;
                                if num_sub > 0 {
                                    pool.push(make_raw(
                                        a * 100 + dl,
                                        -(b * 100 + dr),
                                        format!("{a}/{dl} {MINUS_SIGN} {b}/{dr}"),
                                        canonical(num_sub, den)?,
                                        &["frac_lcm"],
                                        QuestionLayout::Equation,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 12: soma, d1,d2 in 2..=10, d1 != d2, nenhum divide o outro, operandos próprios
        12 => {
            let fracs = irreducible_proper_fractions(2, 10);
            let mut pool = Vec::new();
            for &(a, d1) in &fracs {
                for &(b, d2) in &fracs {
                    if d1 == d2 || d1 % d2 == 0 || d2 % d1 == 0 {
                        continue;
                    }
                    let num = a * d2 + b * d1;
                    let den = d1 * d2;
                    pool.push(make_raw(
                        a * 100 + d1,
                        b * 100 + d2,
                        format!("{a}/{d1} + {b}/{d2}"),
                        canonical(num, den)?,
                        &["frac_lcm"],
                        QuestionLayout::Equation,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 13: subtração, d1,d2 in 2..=10, d1 != d2, nenhum divide o outro, resultado > 0
        13 => {
            let fracs = irreducible_proper_fractions(2, 10);
            let mut pool = Vec::new();
            for &(a, d1) in &fracs {
                for &(b, d2) in &fracs {
                    if d1 == d2 || d1 % d2 == 0 || d2 % d1 == 0 {
                        continue;
                    }
                    let num = a * d2 - b * d1;
                    if num > 0 {
                        let den = d1 * d2;
                        pool.push(make_raw(
                            a * 100 + d1,
                            b * 100 + d2,
                            format!("{a}/{d1} {MINUS_SIGN} {b}/{d2}"),
                            canonical(num, den)?,
                            &["frac_lcm"],
                            QuestionLayout::Equation,
                        ));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 14: multiplicação de duas frações próprias (denominadores 2..=9), resultado canônico (< 1)
        14 => {
            let fracs = irreducible_proper_fractions(2, 9);
            let mut pool = Vec::new();
            for &(a, b) in &fracs {
                for &(c, d) in &fracs {
                    pool.push(make_raw(
                        a * 100 + b,
                        c * 100 + d,
                        format!("{a}/{b} {MULTIPLY_SIGN} {c}/{d}"),
                        canonical(a * c, b * d)?,
                        &["frac_mul"],
                        QuestionLayout::Equation,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 15: inteiro × fração própria (n in 2..=9, den 2..=9), ordem dos fatores aleatória por seed
        15 => {
            let fracs = irreducible_proper_fractions(2, 9);
            let mut base_pairs: Vec<(i64, i64, i64)> = Vec::with_capacity(8 * fracs.len());
            for whole in 2..=9_i64 {
                for &(a, b) in &fracs {
                    base_pairs.push((whole, a, b));
                }
            }

            if n == 0 || base_pairs.is_empty() {
                return Ok(Vec::new());
            }

            let mut chosen: Vec<(i64, i64, i64)> = Vec::with_capacity(n);
            while chosen.len() < n {
                let mut round = base_pairs.clone();
                prng.shuffle(&mut round);
                if let (Some(&prev), Some(&first)) = (chosen.last(), round.first()) {
                    if round.len() > 1 && prev == first {
                        let swap_idx = 1 + (prng.next_bounded((round.len() - 1) as u64) as usize);
                        round.swap(0, swap_idx);
                    }
                }
                let remaining = n - chosen.len();
                chosen.extend(round.into_iter().take(remaining));
            }

            let mut out = Vec::with_capacity(chosen.len());
            for (whole, a, b) in chosen {
                let ans = canonical(whole * a, b)?;
                let prompt = if (prng.next_u64() & 1) == 1 {
                    format!("{a}/{b} {MULTIPLY_SIGN} {whole}")
                } else {
                    format!("{whole} {MULTIPLY_SIGN} {a}/{b}")
                };
                out.push(make_raw(
                    whole,
                    a * 100 + b,
                    prompt,
                    ans,
                    &["frac_mul"],
                    QuestionLayout::Equation,
                ));
            }
            Ok(out)
        }
        // 16: divisão de duas frações próprias (denominadores 2..=9), prompt "a/b ÷ c/d"
        16 => {
            let fracs = irreducible_proper_fractions(2, 9);
            let mut pool = Vec::new();
            for &(a, b) in &fracs {
                for &(c, d) in &fracs {
                    pool.push(make_raw(
                        a * 100 + b,
                        c * 100 + d,
                        format!("{a}/{b} {DIVIDE_SIGN} {c}/{d}"),
                        canonical(a * d, b * c)?,
                        &["frac_div"],
                        QuestionLayout::Equation,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        _ => Err(CoreError::Validation(format!(
            "Etapa inexistente para fractions: {stage_number}"
        ))),
    }
}
