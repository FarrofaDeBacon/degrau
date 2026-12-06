use crate::engine::generators::factors::gcd;
use crate::engine::generators::{
    sample_unique, select_from_pool, RawQuestion, DIVIDE_SIGN, MINUS_SIGN, MULTIPLY_SIGN,
};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{canonical_decimal, format_decimal_units, Answer, QuestionLayout};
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

/// Amostra um decimal positivo sem zero à direita com `scale` casas e parte inteira em `min_int..=max_int`.
fn sample_decimal_no_trailing_zero(
    prng: &mut SplitMix64,
    min_int: i64,
    max_int: i64,
    scale: u8,
) -> i64 {
    let pow = 10_i64.pow(u32::from(scale));
    let int_part = prng.next_range_i64(min_int, max_int);
    // Parte fracionária em 1..pow com último dígito != 0
    let frac = loop {
        let candidate = prng.next_range_i64(1, pow - 1);
        if candidate % 10 != 0 {
            break candidate;
        }
    };
    int_part * pow + frac
}

/// Amostra decimal de 1 casa sem zero à direita no intervalo `[min_tenths..=max_tenths]`.
fn sample_tenths(prng: &mut SplitMix64, min_tenths: i64, max_tenths: i64) -> i64 {
    loop {
        let u = prng.next_range_i64(min_tenths, max_tenths);
        if u % 10 != 0 {
            return u;
        }
    }
}

/// Converte resposta canônica com segurança para uso em `sample_unique` (as entradas são garantidamente válidas).
fn canonical_decimal_checked(units: i64, scale: u8) -> Answer {
    canonical_decimal(units, scale).unwrap_or(Answer::Integer(units))
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: decimal -> fração decimal (décimos): w in 0..=3, u in 1..=9; "w,u = __/10"
        1 => {
            let mut pool = Vec::with_capacity(36);
            for w in 0..=3_i64 {
                for u in 1..=9_i64 {
                    let units = w * 10 + u;
                    pool.push(make_raw(
                        units,
                        10,
                        format!("{w},{u} = __/10"),
                        Answer::Integer(units),
                        "decimal_fraction",
                        QuestionLayout::Blank,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 02: centésimos: w in 0..=2, c in 1..=99 com 10 ∤ c; "w,cc = __/100"
        2 => {
            let mut pool = Vec::with_capacity(270);
            for w in 0..=2_i64 {
                for c in 1..=99_i64 {
                    if c % 10 == 0 {
                        continue;
                    }
                    let units = w * 100 + c;
                    pool.push(make_raw(
                        units,
                        100,
                        format!("{w},{c:02} = __/100"),
                        Answer::Integer(units),
                        "decimal_fraction",
                        QuestionLayout::Blank,
                    ));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 03: fração decimal -> decimal: "n/d", d in {10, 100, 1000}, n in 1..d (10 ∤ n para d >= 100)
        3 => {
            const DENS: [(i64, u8); 3] = [(10, 1), (100, 2), (1000, 3)];
            Ok(sample_unique(
                |rng| {
                    let idx = rng.next_bounded(DENS.len() as u64) as usize;
                    let (d, scale) = DENS[idx];
                    let num = loop {
                        let candidate = rng.next_range_i64(1, d - 1);
                        if d == 10 || candidate % 10 != 0 {
                            break candidate;
                        }
                    };
                    make_raw(
                        num,
                        d,
                        format!("{num}/{d}"),
                        canonical_decimal_checked(num, scale),
                        "decimal_fraction",
                        QuestionLayout::Equation,
                    )
                },
                prng,
                n,
            ))
        }
        // 04: fração comum -> decimal exato: d in {2, 4, 5, 8, 20, 25}, n in 1..d, gcd(n, d) = 1
        4 => {
            let mut pool = Vec::with_capacity(39);
            for d in [2_i64, 4, 5, 8, 20, 25] {
                let mult = 1000 / d;
                for num in 1..d {
                    if gcd(num, d) == 1 {
                        let ans = canonical_decimal(num * mult, 3)?;
                        pool.push(make_raw(
                            num,
                            d,
                            format!("{num}/{d}"),
                            ans,
                            "decimal_fraction",
                            QuestionLayout::Equation,
                        ));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 05: soma de decimais de 1 casa (sem zero à direita), 0,1..9,9
        5 => Ok(sample_unique(
            |rng| {
                let a = sample_tenths(rng, 1, 99);
                let b = sample_tenths(rng, 1, 99);
                make_raw(
                    a,
                    b,
                    format!(
                        "{} + {}",
                        format_decimal_units(a, 1),
                        format_decimal_units(b, 1)
                    ),
                    canonical_decimal_checked(a + b, 1),
                    "decimal_add",
                    QuestionLayout::Equation,
                )
            },
            prng,
            n,
        )),
        // 06: subtração de decimais de 1 casa (sem zero à direita), 0,1..9,9, a > b
        6 => Ok(sample_unique(
            |rng| {
                let (a, b) = loop {
                    let x = sample_tenths(rng, 1, 99);
                    let y = sample_tenths(rng, 1, 99);
                    if x != y {
                        break (x.max(y), x.min(y));
                    }
                };
                make_raw(
                    a,
                    b,
                    format!(
                        "{} {MINUS_SIGN} {}",
                        format_decimal_units(a, 1),
                        format_decimal_units(b, 1)
                    ),
                    canonical_decimal_checked(a - b, 1),
                    "decimal_add",
                    QuestionLayout::Equation,
                )
            },
            prng,
            n,
        )),
        // 07: soma ou subtração, 2 casas (sem zero à direita), valores até 20,00, resultado > 0
        7 => Ok(sample_unique(
            |rng| {
                let is_add = (rng.next_u64() & 1) == 0;
                let a = sample_decimal_no_trailing_zero(rng, 0, 19, 2);
                let b = if is_add {
                    sample_decimal_no_trailing_zero(rng, 0, 19, 2)
                } else {
                    loop {
                        let y = sample_decimal_no_trailing_zero(rng, 0, 19, 2);
                        if y != a {
                            break y;
                        }
                    }
                };
                if is_add {
                    make_raw(
                        a,
                        b,
                        format!(
                            "{} + {}",
                            format_decimal_units(a, 2),
                            format_decimal_units(b, 2)
                        ),
                        canonical_decimal_checked(a + b, 2),
                        "decimal_add",
                        QuestionLayout::Equation,
                    )
                } else {
                    let hi = a.max(b);
                    let lo = a.min(b);
                    make_raw(
                        hi,
                        -lo,
                        format!(
                            "{} {MINUS_SIGN} {}",
                            format_decimal_units(hi, 2),
                            format_decimal_units(lo, 2)
                        ),
                        canonical_decimal_checked(hi - lo, 2),
                        "decimal_add",
                        QuestionLayout::Equation,
                    )
                }
            },
            prng,
            n,
        )),
        // 08: casas diferentes: um operando inteiro ou 1 casa e o outro de 2 casas (inclui inteiro vs 1 casa, ex. "3 − 0,4"), valores até 20, resultado > 0
        8 => Ok(sample_unique(
            |rng| {
                let is_add = (rng.next_u64() & 1) == 0;
                // 3 padrões distintos de escalas: (0, 2), (1, 2) e (0, 1)
                let (s1, s2) = match rng.next_bounded(3) {
                    0 => (0_u8, 2_u8),
                    1 => (1_u8, 2_u8),
                    _ => (0_u8, 1_u8),
                };
                let (scale_a, scale_b) = if (rng.next_u64() & 1) == 0 {
                    (s1, s2)
                } else {
                    (s2, s1)
                };

                let sample_operand = |r: &mut SplitMix64, s: u8| -> (i64, i64) {
                    match s {
                        0 => {
                            let v = r.next_range_i64(1, 20);
                            (v, v * 100)
                        }
                        1 => {
                            let u = sample_decimal_no_trailing_zero(r, 0, 19, 1);
                            (u, u * 10)
                        }
                        _ => {
                            let u = sample_decimal_no_trailing_zero(r, 0, 19, 2);
                            (u, u)
                        }
                    }
                };

                let (mut ua, mut ha) = sample_operand(rng, scale_a);
                let (mut ub, mut hb) = sample_operand(rng, scale_b);
                let (mut sa, mut sb) = (scale_a, scale_b);

                if !is_add {
                    while ha == hb {
                        (ub, hb) = sample_operand(rng, sb);
                    }
                    if ha < hb {
                        std::mem::swap(&mut ua, &mut ub);
                        std::mem::swap(&mut ha, &mut hb);
                        std::mem::swap(&mut sa, &mut sb);
                    }
                }

                let left_key = ha * 4 + i64::from(sa);
                let right_key = hb * 4 + i64::from(sb);
                if is_add {
                    make_raw(
                        left_key,
                        right_key,
                        format!(
                            "{} + {}",
                            format_decimal_units(ua, sa),
                            format_decimal_units(ub, sb)
                        ),
                        canonical_decimal_checked(ha + hb, 2),
                        "decimal_add",
                        QuestionLayout::Equation,
                    )
                } else {
                    make_raw(
                        left_key,
                        -right_key,
                        format!(
                            "{} {MINUS_SIGN} {}",
                            format_decimal_units(ua, sa),
                            format_decimal_units(ub, sb)
                        ),
                        canonical_decimal_checked(ha - hb, 2),
                        "decimal_add",
                        QuestionLayout::Equation,
                    )
                }
            },
            prng,
            n,
        )),
        // 09: maiores: parte inteira até 99, 1 ou 2 casas, soma ou subtração com resultado > 0, valores até 100
        9 => Ok(sample_unique(
            |rng| {
                let is_add = (rng.next_u64() & 1) == 0;
                let sa = if (rng.next_u64() & 1) == 0 {
                    1_u8
                } else {
                    2_u8
                };
                let sb = if (rng.next_u64() & 1) == 0 {
                    1_u8
                } else {
                    2_u8
                };
                let sample_big =
                    |r: &mut SplitMix64, s: u8, min_i: i64, max_i: i64| -> (i64, i64) {
                        let u = sample_decimal_no_trailing_zero(r, min_i, max_i, s);
                        let h = if s == 1 { u * 10 } else { u };
                        (u, h)
                    };

                if is_add {
                    // Parte inteira até 99 e ambos operandos + soma <= 100,00
                    let (ua, ha) = sample_big(rng, sa, 10, 89);
                    let max_b_int = ((10_000 - ha - 1) / 100).min(99);
                    let (ub, hb) = loop {
                        let pair = sample_big(rng, sb, 0, max_b_int);
                        if ha + pair.1 <= 10_000 {
                            break pair;
                        }
                    };
                    make_raw(
                        ha * 4 + i64::from(sa),
                        hb * 4 + i64::from(sb),
                        format!(
                            "{} + {}",
                            format_decimal_units(ua, sa),
                            format_decimal_units(ub, sb)
                        ),
                        canonical_decimal_checked(ha + hb, 2),
                        "decimal_add",
                        QuestionLayout::Equation,
                    )
                } else {
                    let (mut ua, mut ha) = sample_big(rng, sa, 10, 99);
                    let (mut ub, mut hb) = loop {
                        let pair = sample_big(rng, sb, 1, 99);
                        if pair.1 != ha {
                            break pair;
                        }
                    };
                    let (mut sa_f, mut sb_f) = (sa, sb);
                    if ha < hb {
                        std::mem::swap(&mut ua, &mut ub);
                        std::mem::swap(&mut ha, &mut hb);
                        std::mem::swap(&mut sa_f, &mut sb_f);
                    }
                    make_raw(
                        ha * 4 + i64::from(sa_f),
                        -(hb * 4 + i64::from(sb_f)),
                        format!(
                            "{} {MINUS_SIGN} {}",
                            format_decimal_units(ua, sa_f),
                            format_decimal_units(ub, sb_f)
                        ),
                        canonical_decimal_checked(ha - hb, 2),
                        "decimal_add",
                        QuestionLayout::Equation,
                    )
                }
            },
            prng,
            n,
        )),
        // 10: multiplicar por 10, 100 ou 1000: d com 1 a 3 casas (sem zero à direita), d < 100
        10 => Ok(sample_unique(
            |rng| {
                let scale = (rng.next_bounded(3) + 1) as u8;
                let k = (rng.next_bounded(3) + 1) as u8;
                let u = sample_decimal_no_trailing_zero(rng, 0, 99, scale);
                let factor = 10_i64.pow(u32::from(k));
                let ans = if k >= scale {
                    Answer::Integer(u * 10_i64.pow(u32::from(k - scale)))
                } else {
                    canonical_decimal_checked(u, scale - k)
                };
                make_raw(
                    u * 4 + i64::from(scale),
                    factor,
                    format!(
                        "{} {MULTIPLY_SIGN} {factor}",
                        format_decimal_units(u, scale)
                    ),
                    ans,
                    "decimal_shift",
                    QuestionLayout::Equation,
                )
            },
            prng,
            n,
        )),
        // 11: dividir por 10, 100 ou 1000: x inteiro (2..=99999) ou decimal (1 a 3 casas)
        11 => Ok(sample_unique(
            |rng| {
                let k = (rng.next_bounded(3) + 1) as u8;
                let factor = 10_i64.pow(u32::from(k));
                let is_int = (rng.next_u64() & 1) == 0;
                let (u, scale) = if is_int {
                    // Variedade entre faixas de 1 a 5 dígitos em 2..=99999
                    let val = match rng.next_bounded(4) {
                        0 => rng.next_range_i64(2, 99),
                        1 => rng.next_range_i64(100, 999),
                        2 => rng.next_range_i64(1_000, 9_999),
                        _ => rng.next_range_i64(10_000, 99_999),
                    };
                    (val, 0_u8)
                } else {
                    let s = (rng.next_bounded(3) + 1) as u8;
                    let val = sample_decimal_no_trailing_zero(rng, 0, 99, s);
                    (val, s)
                };
                let ans = canonical_decimal_checked(u, scale + k);
                make_raw(
                    u * 4 + i64::from(scale),
                    factor,
                    format!("{} {DIVIDE_SIGN} {factor}", format_decimal_units(u, scale)),
                    ans,
                    "decimal_shift",
                    QuestionLayout::Equation,
                )
            },
            prng,
            n,
        )),
        // 12: decimal × inteiro: decimal 1 casa (sem zero à direita) 0,2..9,9, inteiro n in 2..=9, ordem aleatória por seed
        12 => {
            let mut base_pairs: Vec<(i64, i64)> = Vec::with_capacity(89 * 8);
            for d_u in 2..=99_i64 {
                if d_u % 10 == 0 {
                    continue;
                }
                for factor in 2..=9_i64 {
                    base_pairs.push((d_u, factor));
                }
            }

            if n == 0 || base_pairs.is_empty() {
                return Ok(Vec::new());
            }

            let mut chosen: Vec<(i64, i64)> = Vec::with_capacity(n);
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
            for (d_u, factor) in chosen {
                let ans = canonical_decimal(d_u * factor, 1)?;
                let d_str = format_decimal_units(d_u, 1);
                let prompt = if (prng.next_u64() & 1) == 1 {
                    format!("{factor} {MULTIPLY_SIGN} {d_str}")
                } else {
                    format!("{d_str} {MULTIPLY_SIGN} {factor}")
                };
                out.push(make_raw(
                    d_u,
                    factor,
                    prompt,
                    ans,
                    "decimal_mul",
                    QuestionLayout::Equation,
                ));
            }
            Ok(out)
        }
        // 13: decimal × decimal: ambos com exatamente 1 casa (sem zero à direita), 0,2..9,9
        13 => Ok(sample_unique(
            |rng| {
                let a = sample_tenths(rng, 2, 99);
                let b = sample_tenths(rng, 2, 99);
                make_raw(
                    a,
                    b,
                    format!(
                        "{} {MULTIPLY_SIGN} {}",
                        format_decimal_units(a, 1),
                        format_decimal_units(b, 1)
                    ),
                    canonical_decimal_checked(a * b, 2),
                    "decimal_mul",
                    QuestionLayout::Equation,
                )
            },
            prng,
            n,
        )),
        // 14: decimal ÷ inteiro (exata): divisor n in 2..=9, quociente q com 1 ou 2 casas (sem zero à direita), dividendo = q × n canônico
        14 => Ok(sample_unique(
            |rng| {
                let divisor = rng.next_range_i64(2, 9);
                let q_scale = if (rng.next_u64() & 1) == 0 {
                    1_u8
                } else {
                    2_u8
                };
                let q_u = sample_decimal_no_trailing_zero(rng, 0, 9, q_scale);
                let dividend = canonical_decimal_checked(q_u * divisor, q_scale);
                let ans = canonical_decimal_checked(q_u, q_scale);
                make_raw(
                    q_u * 4 + i64::from(q_scale),
                    divisor,
                    format!("{dividend} {DIVIDE_SIGN} {divisor}"),
                    ans,
                    "decimal_div",
                    QuestionLayout::Equation,
                )
            },
            prng,
            n,
        )),
        // 15: inteiro ÷ inteiro com resultado decimal exato: d in {2, 4, 5, 8, 20, 25}, n in 1..=200, d ∤ n
        15 => {
            const DENS: [i64; 6] = [2, 4, 5, 8, 20, 25];
            Ok(sample_unique(
                |rng| {
                    let d = DENS[rng.next_bounded(DENS.len() as u64) as usize];
                    let num = loop {
                        let candidate = rng.next_range_i64(1, 200);
                        if candidate % d != 0 {
                            break candidate;
                        }
                    };
                    let ans = canonical_decimal_checked(num * (1000 / d), 3);
                    make_raw(
                        num,
                        d,
                        format!("{num} {DIVIDE_SIGN} {d}"),
                        ans,
                        "decimal_div",
                        QuestionLayout::Equation,
                    )
                },
                prng,
                n,
            ))
        }
        // 16: decimal ÷ decimal (exata): b 1 casa (0,2..9,9), q inteiro (2..=50) ou 1 casa (sem zero à direita), a = q × b canônico
        16 => Ok(sample_unique(
            |rng| {
                let b_u = sample_tenths(rng, 2, 99);
                let is_int_q = (rng.next_u64() & 1) == 0;
                let (q_u, q_scale, dividend, ans) = if is_int_q {
                    let q = rng.next_range_i64(2, 50);
                    let a = canonical_decimal_checked(q * b_u, 1);
                    (q, 0_u8, a, Answer::Integer(q))
                } else {
                    let q = sample_tenths(rng, 2, 99);
                    let a = canonical_decimal_checked(q * b_u, 2);
                    (q, 1_u8, a, canonical_decimal_checked(q, 1))
                };
                make_raw(
                    q_u * 2 + i64::from(q_scale),
                    b_u,
                    format!("{dividend} {DIVIDE_SIGN} {}", format_decimal_units(b_u, 1)),
                    ans,
                    "decimal_div",
                    QuestionLayout::Equation,
                )
            },
            prng,
            n,
        )),
        _ => Err(CoreError::Validation(format!(
            "Etapa inexistente para decimals: {stage_number}"
        ))),
    }
}
