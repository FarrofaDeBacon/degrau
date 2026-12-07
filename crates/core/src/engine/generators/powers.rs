use crate::engine::generators::{
    sample_unique, select_from_pool, RawQuestion, MINUS_SIGN, MULTIPLY_SIGN,
};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{Answer, QuestionLayout};
use crate::error::{CoreError, Result};

const SQRT_SIGN: char = '\u{221A}';

fn make_raw(left: i64, right: i64, prompt: String, answer: i64, tags: &[&str]) -> RawQuestion {
    RawQuestion {
        left,
        right,
        prompt,
        answer: Answer::Integer(answer),
        error_tags: tags.iter().map(|t| (*t).to_string()).collect(),
        layout: QuestionLayout::Equation,
    }
}

fn int_pow(base: i64, exp: u32) -> i64 {
    base.pow(exp)
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: quadrados: n in 2..=10; "n^2"
        1 => {
            let mut pool = Vec::with_capacity(9);
            for base in 2..=10_i64 {
                pool.push(make_raw(
                    base,
                    2,
                    format!("{base}^2"),
                    base * base,
                    &["power"],
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 02: quadrados maiores: n in {11..=20, 25, 30}; "n^2"
        2 => {
            const BASES: [i64; 12] = [11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 25, 30];
            let mut pool = Vec::with_capacity(BASES.len());
            for base in BASES {
                pool.push(make_raw(
                    base,
                    2,
                    format!("{base}^2"),
                    base * base,
                    &["power"],
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 03: cubos: n in {2, 3, 4, 5, 6, 10}; "n^3"
        3 => {
            const BASES: [i64; 6] = [2, 3, 4, 5, 6, 10];
            let mut pool = Vec::with_capacity(BASES.len());
            for base in BASES {
                pool.push(make_raw(
                    base,
                    3,
                    format!("{base}^3"),
                    base * base * base,
                    &["power"],
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 04: potências de 2: "2^k", k in 2..=10
        4 => {
            let mut pool = Vec::with_capacity(9);
            for exp in 2..=10_u32 {
                pool.push(make_raw(
                    2,
                    i64::from(exp),
                    format!("2^{exp}"),
                    int_pow(2, exp),
                    &["power"],
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 05: potências de 10: "10^k", k in 2..=6
        5 => {
            let mut pool = Vec::with_capacity(5);
            for exp in 2..=6_u32 {
                pool.push(make_raw(
                    10,
                    i64::from(exp),
                    format!("10^{exp}"),
                    int_pow(10, exp),
                    &["power"],
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 06: potências diversas: (base in 2..=9, exp in {3,4}) ou (base in 2..=4, exp in {5,6}), res <= 10000
        6 => {
            let mut pool = Vec::with_capacity(22);
            for exp in [3_u32, 4] {
                for base in 2..=9_i64 {
                    let val = int_pow(base, exp);
                    if val <= 10_000 {
                        pool.push(make_raw(
                            base,
                            i64::from(exp),
                            format!("{base}^{exp}"),
                            val,
                            &["power"],
                        ));
                    }
                }
            }
            for exp in [5_u32, 6] {
                for base in 2..=4_i64 {
                    let val = int_pow(base, exp);
                    if val <= 10_000 {
                        pool.push(make_raw(
                            base,
                            i64::from(exp),
                            format!("{base}^{exp}"),
                            val,
                            &["power"],
                        ));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 07: expoentes 0 e 1: "n^1" (n) e "n^0" (1), n in 2..=99, tipo escolhido por seed
        7 => Ok(sample_unique(
            |rng| {
                let base = rng.next_range_i64(2, 99);
                let is_one = rng.next_bounded(2) == 0;
                if is_one {
                    make_raw(base, 1, format!("{base}^1"), base, &["power"])
                } else {
                    make_raw(-base, 0, format!("{base}^0"), 1, &["power"])
                }
            },
            prng,
            n,
        )),
        // 08: raiz quadrada exata: "√n" com n = m², m in 2..=10
        8 => {
            let mut pool = Vec::with_capacity(9);
            for m in 2..=10_i64 {
                let rad = m * m;
                pool.push(make_raw(rad, m, format!("{SQRT_SIGN}{rad}"), m, &["root"]));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 09: raiz quadrada exata maior: n = m², m in {11..=20, 25, 30}
        9 => {
            const ROOTS: [i64; 12] = [11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 25, 30];
            let mut pool = Vec::with_capacity(ROOTS.len());
            for m in ROOTS {
                let rad = m * m;
                pool.push(make_raw(rad, m, format!("{SQRT_SIGN}{rad}"), m, &["root"]));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 10: expressões com potências: n + a^b, n − a^b, a^b − n, n × a^b, a^b + c^d
        10 => {
            // Pares (a, b) com a in 2..=6, b in {2,3} e a^b < 30 para "n − a^b" > 0 com n in 2..=30
            const SMALL_POWERS: [(i64, u32); 6] = [(2, 2), (3, 2), (4, 2), (5, 2), (2, 3), (3, 3)];
            Ok(sample_unique(
                |rng| {
                    let form = rng.next_bounded(5) as i64;
                    match form {
                        0 => {
                            // n + a^b
                            let val_n = rng.next_range_i64(2, 30);
                            let a = rng.next_range_i64(2, 6);
                            let b = if rng.next_bounded(2) == 0 { 2_u32 } else { 3 };
                            let ans = val_n + int_pow(a, b);
                            let left = (form << 32) | (val_n << 16) | a;
                            let right = i64::from(b);
                            make_raw(
                                left,
                                right,
                                format!("{val_n} + {a}^{b}"),
                                ans,
                                &["power", "order_ops"],
                            )
                        }
                        1 => {
                            // n − a^b (resultado positivo)
                            let (a, b) =
                                SMALL_POWERS[rng.next_bounded(SMALL_POWERS.len() as u64) as usize];
                            let p = int_pow(a, b);
                            let val_n = rng.next_range_i64(p + 1, 30);
                            let ans = val_n - p;
                            let left = (form << 32) | (val_n << 16) | a;
                            let right = i64::from(b);
                            make_raw(
                                left,
                                right,
                                format!("{val_n} {MINUS_SIGN} {a}^{b}"),
                                ans,
                                &["power", "order_ops"],
                            )
                        }
                        2 => {
                            // a^b − n (resultado positivo)
                            let a = rng.next_range_i64(2, 6);
                            let b = if rng.next_bounded(2) == 0 { 2_u32 } else { 3 };
                            let p = int_pow(a, b);
                            let max_n = 30_i64.min(p - 1);
                            let val_n = rng.next_range_i64(2, max_n);
                            let ans = p - val_n;
                            let left = (form << 32) | (val_n << 16) | a;
                            let right = i64::from(b);
                            make_raw(
                                left,
                                right,
                                format!("{a}^{b} {MINUS_SIGN} {val_n}"),
                                ans,
                                &["power", "order_ops"],
                            )
                        }
                        3 => {
                            // n × a^b (n in 2..=9)
                            let val_n = rng.next_range_i64(2, 9);
                            let a = rng.next_range_i64(2, 6);
                            let b = if rng.next_bounded(2) == 0 { 2_u32 } else { 3 };
                            let ans = val_n * int_pow(a, b);
                            let left = (form << 32) | (val_n << 16) | a;
                            let right = i64::from(b);
                            make_raw(
                                left,
                                right,
                                format!("{val_n} {MULTIPLY_SIGN} {a}^{b}"),
                                ans,
                                &["power", "order_ops"],
                            )
                        }
                        _ => {
                            // a^b + c^d
                            let a = rng.next_range_i64(2, 6);
                            let b = if rng.next_bounded(2) == 0 { 2_u32 } else { 3 };
                            let c = rng.next_range_i64(2, 6);
                            let d = if rng.next_bounded(2) == 0 { 2_u32 } else { 3 };
                            let ans = int_pow(a, b) + int_pow(c, d);
                            let left = (form << 32) | (a << 16) | i64::from(b);
                            let right = (c << 16) | i64::from(d);
                            make_raw(
                                left,
                                right,
                                format!("{a}^{b} + {c}^{d}"),
                                ans,
                                &["power", "order_ops"],
                            )
                        }
                    }
                },
                prng,
                n,
            ))
        }
        // 11: expressões com raízes: √a + √b, √a − √b (a>b), n × √a, √a × n, n + √a, n − √a (>0)
        11 => Ok(sample_unique(
            |rng| {
                let form = rng.next_bounded(6) as i64;
                match form {
                    0 => {
                        let ma = rng.next_range_i64(2, 12);
                        let mb = rng.next_range_i64(2, 12);
                        let (a, b) = (ma * ma, mb * mb);
                        make_raw(
                            (form << 16) | ma,
                            mb,
                            format!("{SQRT_SIGN}{a} + {SQRT_SIGN}{b}"),
                            ma + mb,
                            &["root", "order_ops"],
                        )
                    }
                    1 => {
                        let ma = rng.next_range_i64(3, 12);
                        let mb = rng.next_range_i64(2, ma - 1);
                        let (a, b) = (ma * ma, mb * mb);
                        make_raw(
                            (form << 16) | ma,
                            mb,
                            format!("{SQRT_SIGN}{a} {MINUS_SIGN} {SQRT_SIGN}{b}"),
                            ma - mb,
                            &["root", "order_ops"],
                        )
                    }
                    2 => {
                        let val_n = rng.next_range_i64(2, 9);
                        let ma = rng.next_range_i64(2, 12);
                        let a = ma * ma;
                        make_raw(
                            (form << 16) | val_n,
                            ma,
                            format!("{val_n} {MULTIPLY_SIGN} {SQRT_SIGN}{a}"),
                            val_n * ma,
                            &["root", "order_ops"],
                        )
                    }
                    3 => {
                        let ma = rng.next_range_i64(2, 12);
                        let val_n = rng.next_range_i64(2, 9);
                        let a = ma * ma;
                        make_raw(
                            (form << 16) | ma,
                            val_n,
                            format!("{SQRT_SIGN}{a} {MULTIPLY_SIGN} {val_n}"),
                            ma * val_n,
                            &["root", "order_ops"],
                        )
                    }
                    4 => {
                        let val_n = rng.next_range_i64(2, 20);
                        let ma = rng.next_range_i64(2, 12);
                        let a = ma * ma;
                        make_raw(
                            (form << 16) | val_n,
                            ma,
                            format!("{val_n} + {SQRT_SIGN}{a}"),
                            val_n + ma,
                            &["root", "order_ops"],
                        )
                    }
                    _ => {
                        let ma = rng.next_range_i64(2, 12);
                        let val_n = rng.next_range_i64(ma + 1, 20);
                        let a = ma * ma;
                        make_raw(
                            (form << 16) | val_n,
                            ma,
                            format!("{val_n} {MINUS_SIGN} {SQRT_SIGN}{a}"),
                            val_n - ma,
                            &["root", "order_ops"],
                        )
                    }
                }
            },
            prng,
            n,
        )),
        // 12: Pitágoras: 9 triplas, formas √(a^2 + b^2) (ordem aleatória) e √(c^2 − a^2)
        12 => {
            const TRIPLES: [(i64, i64, i64); 9] = [
                (3, 4, 5),
                (6, 8, 10),
                (5, 12, 13),
                (8, 15, 17),
                (9, 12, 15),
                (12, 16, 20),
                (7, 24, 25),
                (15, 20, 25),
                (20, 21, 29),
            ];
            let mut pool = Vec::with_capacity(TRIPLES.len() * 3);
            for (a, b, c) in TRIPLES {
                pool.push(make_raw(
                    (1 << 16) | a,
                    b,
                    format!("{SQRT_SIGN}({a}^2 + {b}^2)"),
                    c,
                    &["root", "pythagoras"],
                ));
                pool.push(make_raw(
                    (2 << 16) | b,
                    a,
                    format!("{SQRT_SIGN}({b}^2 + {a}^2)"),
                    c,
                    &["root", "pythagoras"],
                ));
                pool.push(make_raw(
                    (3 << 16) | c,
                    a,
                    format!("{SQRT_SIGN}({c}^2 {MINUS_SIGN} {a}^2)"),
                    b,
                    &["root", "pythagoras"],
                ));
            }
            Ok(select_from_pool(pool, prng, n))
        }
        _ => Err(CoreError::Validation(format!(
            "Etapa inexistente para potências e raízes: powers.{stage_number:02}"
        ))),
    }
}
