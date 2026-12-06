use crate::engine::generators::{select_from_pool, RawQuestion};
use crate::engine::prng::SplitMix64;
use crate::engine::question::{Answer, QuestionLayout};
use crate::error::{CoreError, Result};

/// Algoritmo de Euclides em aritmética inteira exata.
pub(crate) fn gcd(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Mínimo múltiplo comum em aritmética inteira exata (divide antes de multiplicar).
pub(crate) fn lcm(a: i64, b: i64) -> i64 {
    let g = gcd(a, b);
    if g == 0 {
        return 0;
    }
    (a / g).saturating_mul(b)
}

fn make_sequence_question(terms: [i64; 4], hidden_pos: usize) -> RawQuestion {
    let mut rendered: Vec<String> = Vec::with_capacity(4);
    let mut answer_val = terms[3];
    for (idx, &term) in terms.iter().enumerate() {
        if idx == hidden_pos {
            rendered.push("__".to_string());
            answer_val = term;
        } else {
            rendered.push(term.to_string());
        }
    }

    RawQuestion {
        left: terms[0],
        right: terms[1] - terms[0],
        prompt: rendered.join(", "),
        answer: Answer::Integer(answer_val),
        error_tags: vec!["multiples".to_string()],
        layout: QuestionLayout::Blank,
    }
}

/// Seleciona `n` pares não ordenados `(low, high)` do pool (sem repetir par quando `pool.len() >= n`),
/// e sorteia pela seed a ordem de exibição `(x, y)` de cada questão `MMC(x, y)` ou `MDC(x, y)`.
fn select_pair_questions(
    pairs: Vec<(i64, i64)>,
    prng: &mut SplitMix64,
    n: usize,
    label: &str,
    tag: &str,
    compute_answer: fn(i64, i64) -> i64,
) -> Vec<RawQuestion> {
    if n == 0 || pairs.is_empty() {
        return Vec::new();
    }

    let mut chosen: Vec<(i64, i64)> = Vec::with_capacity(n);
    while chosen.len() < n {
        let mut round = pairs.clone();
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

    chosen
        .into_iter()
        .map(|(a, b)| {
            let (x, y) = if (prng.next_u64() & 1) == 1 {
                (b, a)
            } else {
                (a, b)
            };
            let ans = compute_answer(a, b);
            RawQuestion {
                left: x,
                right: y,
                prompt: format!("{label}({x}, {y})"),
                answer: Answer::Integer(ans),
                error_tags: vec![tag.to_string()],
                layout: QuestionLayout::Equation,
            }
        })
        .collect()
}

pub(crate) fn generate(
    stage_number: u8,
    prng: &mut SplitMix64,
    n: usize,
) -> Result<Vec<RawQuestion>> {
    match stage_number {
        // 01: Sequência de múltiplos (próximo termo): s in 2..=9, k in 1..=4 (32 itens únicos)
        1 => {
            let mut pool = Vec::with_capacity(32);
            for s in 2..=9_i64 {
                for k in 1..=4_i64 {
                    let terms = [k * s, (k + 1) * s, (k + 2) * s, (k + 3) * s];
                    pool.push(make_sequence_question(terms, 3));
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 02: Termo faltante em múltiplos: s in 2..=12, k in 1..=4, 4 posições (176 itens únicos)
        2 => {
            let mut pool = Vec::with_capacity(176);
            for s in 2..=12_i64 {
                for k in 1..=4_i64 {
                    let terms = [k * s, (k + 1) * s, (k + 2) * s, (k + 3) * s];
                    for hidden_pos in 0..4_usize {
                        pool.push(make_sequence_question(terms, hidden_pos));
                    }
                }
            }
            Ok(select_from_pool(pool, prng, n))
        }
        // 03: MMC quando um é múltiplo do outro: a in 2..=10, m in 2..=4, b = a*m (27 pares únicos)
        3 => {
            let mut pairs = Vec::with_capacity(27);
            for a in 2..=10_i64 {
                for m in 2..=4_i64 {
                    pairs.push((a, a * m));
                }
            }
            Ok(select_pair_questions(pairs, prng, n, "MMC", "lcm", lcm))
        }
        // 04: MMC entre números até 10: a, b in 2..=10, a != b, nenhum divide o outro, lcm <= 90 (28 pares únicos)
        4 => {
            let mut pairs = Vec::with_capacity(28);
            for a in 2..=10_i64 {
                for b in (a + 1)..=10_i64 {
                    if b % a != 0 && lcm(a, b) <= 90 {
                        pairs.push((a, b));
                    }
                }
            }
            Ok(select_pair_questions(pairs, prng, n, "MMC", "lcm", lcm))
        }
        // 05: MDC quando um divide o outro: b in 2..=10, m in 2..=6, a = b*m (45 pares únicos)
        5 => {
            let mut pairs = Vec::with_capacity(45);
            for b in 2..=10_i64 {
                for m in 2..=6_i64 {
                    pairs.push((b, b * m));
                }
            }
            Ok(select_pair_questions(pairs, prng, n, "MDC", "gcd", gcd))
        }
        // 06: MDC até 30 com divisor comum >= 2, nenhum divide o outro
        6 => {
            let mut pairs = Vec::new();
            for a in 6..=30_i64 {
                for b in (a + 1)..=30_i64 {
                    if b % a != 0 && gcd(a, b) >= 2 {
                        pairs.push((a, b));
                    }
                }
            }
            Ok(select_pair_questions(pairs, prng, n, "MDC", "gcd", gcd))
        }
        // 07: MMC entre 11 e 20 (inclui primos entre si), lcm <= 380 (45 pares únicos)
        7 => {
            let mut pairs = Vec::with_capacity(45);
            for a in 11..=20_i64 {
                for b in (a + 1)..=20_i64 {
                    if lcm(a, b) <= 380 {
                        pairs.push((a, b));
                    }
                }
            }
            Ok(select_pair_questions(pairs, prng, n, "MMC", "lcm", lcm))
        }
        // 08: MDC entre 20 e 100 com divisor comum >= 4, nenhum divide o outro
        8 => {
            let mut pairs = Vec::new();
            for a in 20..=100_i64 {
                for b in (a + 1)..=100_i64 {
                    if b % a != 0 && gcd(a, b) >= 4 {
                        pairs.push((a, b));
                    }
                }
            }
            Ok(select_pair_questions(pairs, prng, n, "MDC", "gcd", gcd))
        }
        _ => Err(CoreError::Validation(format!(
            "Etapa inexistente para factors: {stage_number}"
        ))),
    }
}
