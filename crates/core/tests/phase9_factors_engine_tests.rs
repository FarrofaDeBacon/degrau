use degrau_core::engine::{
    check_answer, generate_block, Answer, Question, QuestionLayout, StageId, Track, ENGINE_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const GOLDEN_V2_SEED: u64 = 2026_1205;
const BLOCK_SIZE: usize = 20;

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct GoldenSnapshot {
    engine_version: u32,
    seed: u64,
    block_size: usize,
    stages: BTreeMap<String, Vec<Question>>,
}

/// Implementação independente de MDC via algoritmo de Euclides.
fn independent_euclid_gcd(mut a: i64, mut b: i64) -> i64 {
    assert!(a > 0 && b > 0);
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Implementação independente de MDC por força bruta (para dupla conferência).
fn independent_brute_force_gcd(a: i64, b: i64) -> i64 {
    let limit = a.min(b);
    for d in (1..=limit).rev() {
        if a % d == 0 && b % d == 0 {
            return d;
        }
    }
    1
}

/// Implementação independente de MMC por busca direta de múltiplos (força bruta).
fn independent_brute_force_lcm(a: i64, b: i64) -> i64 {
    let step = a.max(b);
    let other = a.min(b);
    let mut candidate = step;
    while candidate % other != 0 {
        candidate += step;
    }
    candidate
}

fn parse_pair_prompt(prompt: &str, prefix: &str) -> (i64, i64) {
    assert_eq!(prompt, prompt.trim(), "Prompt não pode ter espaços extras");
    assert!(!prompt.contains('='), "Prompt não pode conter '='");
    let inner = prompt
        .strip_prefix(&format!("{prefix}("))
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or_else(|| panic!("Formato inesperado para {prefix}: '{prompt}'"));
    let parts: Vec<&str> = inner.split(", ").collect();
    assert_eq!(parts.len(), 2, "Esperados 2 operandos em '{prompt}'");
    let x = parts[0].parse::<i64>().expect("operando x inteiro");
    let y = parts[1].parse::<i64>().expect("operando y inteiro");
    assert!(
        x >= 2 && y >= 2,
        "Operandos nunca podem ser 0 ou 1: '{prompt}'"
    );
    (x, y)
}

#[test]
fn factors_8_stages_1000_seeds_exhaustive_validation_against_euclid_and_brute_force() {
    assert_eq!(ENGINE_VERSION, 2);

    for stage_num in 1..=8_u8 {
        let stage = StageId::new(Track::Factors, stage_num).expect("valid factors stage");
        let mut saw_x_lt_y = false;
        let mut saw_x_gt_y = false;
        let mut saw_hidden_positions: HashSet<usize> = HashSet::new();
        let mut saw_coprime_in_07 = false;

        for seed in 0..1000_u64 {
            let block = generate_block(&stage, seed, BLOCK_SIZE)
                .unwrap_or_else(|e| panic!("Falha em {stage} seed {seed}: {e}"));
            assert_eq!(block.len(), BLOCK_SIZE);

            // Determinismo: repetir mesma seed produz saída idêntica
            if seed < 25 {
                let repeat = generate_block(&stage, seed, BLOCK_SIZE).expect("repeat");
                assert_eq!(
                    block, repeat,
                    "Saída não determinística em {stage} seed {seed}"
                );
            }

            let mut seen_prompts: HashSet<String> = HashSet::with_capacity(BLOCK_SIZE);
            let mut seen_unordered_pairs: HashSet<(i64, i64)> = HashSet::with_capacity(BLOCK_SIZE);

            for q in &block {
                assert_eq!(q.stage_id, stage);
                assert!(
                    seen_prompts.insert(q.prompt.clone()),
                    "Prompt repetido dentro do bloco em {stage} seed {seed}: '{}'",
                    q.prompt
                );

                let Answer::Integer(ans) = q.answer else {
                    panic!("Resposta de factors deve ser Integer");
                };
                assert!(
                    ans > 1,
                    "Resposta nunca pode ser 0 ou 1 em {stage}: {} -> {ans}",
                    q.prompt
                );

                // Validação de check_answer (aceita resposta formatada, rejeita inválidos)
                assert!(check_answer(q, &ans.to_string()));
                assert!(check_answer(q, &format!("  {ans}  ")));
                assert!(!check_answer(q, ""));
                assert!(!check_answer(q, &(ans + 1).to_string()));
                assert!(!check_answer(q, "abc"));

                match stage_num {
                    1 | 2 => {
                        assert_eq!(q.layout, QuestionLayout::Blank);
                        assert_eq!(q.error_tags, vec!["multiples"]);
                        assert!(!q.prompt.contains('='));

                        let parts: Vec<&str> = q.prompt.split(", ").collect();
                        assert_eq!(parts.len(), 4);
                        let blank_idx = parts
                            .iter()
                            .position(|&p| p == "__")
                            .expect("lacuna '__' obrigatória");
                        assert_eq!(parts.iter().filter(|&&p| p == "__").count(), 1);

                        if stage_num == 1 {
                            assert_eq!(blank_idx, 3, "factors.01 oculta sempre o último termo");
                        } else {
                            saw_hidden_positions.insert(blank_idx);
                        }

                        let mut terms = [0_i64; 4];
                        for (i, part) in parts.iter().enumerate() {
                            terms[i] = if i == blank_idx {
                                ans
                            } else {
                                part.parse::<i64>().expect("termo inteiro")
                            };
                            assert!(terms[i] >= 2);
                        }

                        let s = terms[1] - terms[0];
                        assert_eq!(terms[2] - terms[1], s);
                        assert_eq!(terms[3] - terms[2], s);
                        let max_s = if stage_num == 1 { 9 } else { 12 };
                        assert!(
                            (2..=max_s).contains(&s),
                            "Passo fora do intervalo em {stage}: {s}"
                        );
                        assert_eq!(terms[0] % s, 0);
                        let k = terms[0] / s;
                        assert!((1..=4).contains(&k), "k fora de 1..=4 em {stage}: {k}");
                    }
                    3 | 4 | 7 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["lcm"]);
                        let (x, y) = parse_pair_prompt(&q.prompt, "MMC");
                        assert_ne!(x, y);
                        if x < y {
                            saw_x_lt_y = true;
                        } else {
                            saw_x_gt_y = true;
                        }
                        let lo = x.min(y);
                        let hi = x.max(y);
                        assert!(
                            seen_unordered_pairs.insert((lo, hi)),
                            "Par não ordenado repetido no mesmo bloco em {stage} seed {seed}: ({lo}, {hi})"
                        );

                        let g_euclid = independent_euclid_gcd(lo, hi);
                        let g_brute = independent_brute_force_gcd(lo, hi);
                        assert_eq!(g_euclid, g_brute);
                        let l_euclid = (lo / g_euclid) * hi;
                        let l_brute = independent_brute_force_lcm(lo, hi);
                        assert_eq!(l_euclid, l_brute);
                        assert_eq!(ans, l_brute);

                        match stage_num {
                            3 => {
                                assert!((2..=10).contains(&lo));
                                assert_eq!(hi % lo, 0);
                                let m = hi / lo;
                                assert!((2..=4).contains(&m));
                                assert_eq!(ans, hi);
                            }
                            4 => {
                                assert!((2..=10).contains(&lo) && (2..=10).contains(&hi));
                                assert_ne!(
                                    hi % lo,
                                    0,
                                    "factors.04 não pode ter divisibilidade direta"
                                );
                                assert!(ans <= 90, "factors.04 exige lcm <= 90, obteve {ans}");
                            }
                            7 => {
                                assert!((11..=20).contains(&lo) && (11..=20).contains(&hi));
                                assert!(ans <= 380, "factors.07 exige lcm <= 380, obteve {ans}");
                                if g_euclid == 1 {
                                    saw_coprime_in_07 = true;
                                }
                            }
                            _ => unreachable!(),
                        }
                    }
                    5 | 6 | 8 => {
                        assert_eq!(q.layout, QuestionLayout::Equation);
                        assert_eq!(q.error_tags, vec!["gcd"]);
                        let (x, y) = parse_pair_prompt(&q.prompt, "MDC");
                        assert_ne!(x, y);
                        if x < y {
                            saw_x_lt_y = true;
                        } else {
                            saw_x_gt_y = true;
                        }
                        let lo = x.min(y);
                        let hi = x.max(y);
                        assert!(
                            seen_unordered_pairs.insert((lo, hi)),
                            "Par não ordenado repetido no mesmo bloco em {stage} seed {seed}: ({lo}, {hi})"
                        );

                        let g_euclid = independent_euclid_gcd(lo, hi);
                        let g_brute = independent_brute_force_gcd(lo, hi);
                        assert_eq!(g_euclid, g_brute);
                        assert_eq!(ans, g_brute);

                        match stage_num {
                            5 => {
                                assert!((2..=10).contains(&lo));
                                assert_eq!(hi % lo, 0);
                                let m = hi / lo;
                                assert!((2..=6).contains(&m));
                                assert_eq!(ans, lo);
                            }
                            6 => {
                                assert!((6..=30).contains(&lo) && (6..=30).contains(&hi));
                                assert!(ans >= 2);
                                assert_ne!(hi % lo, 0);
                            }
                            8 => {
                                assert!((20..=100).contains(&lo) && (20..=100).contains(&hi));
                                assert!(ans >= 4);
                                assert_ne!(hi % lo, 0);
                            }
                            _ => unreachable!(),
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }

        // Variação entre seeds distintas
        let b0 = generate_block(&stage, 10, BLOCK_SIZE).expect("b0");
        let b1 = generate_block(&stage, 11, BLOCK_SIZE).expect("b1");
        assert_ne!(
            b0, b1,
            "Seeds distintas devem gerar blocos distintos em {stage}"
        );

        if stage_num == 2 {
            assert_eq!(
                saw_hidden_positions.len(),
                4,
                "factors.02 deve ocultar todas as 4 posições ao longo das seeds"
            );
        }
        if stage_num >= 3 {
            assert!(
                saw_x_lt_y && saw_x_gt_y,
                "Ordem dos operandos deve variar por seed em {stage}"
            );
        }
        if stage_num == 7 {
            assert!(
                saw_coprime_in_07,
                "factors.07 deve incluir pares primos entre si"
            );
        }
    }
}

#[test]
fn golden_snapshot_matches_engine_v2_factors_output() {
    let mut stages = BTreeMap::new();
    for num in 1..=8_u8 {
        let stage = StageId::new(Track::Factors, num).expect("factors stage");
        let block = generate_block(&stage, GOLDEN_V2_SEED, BLOCK_SIZE).expect("factors block");
        stages.insert(stage.to_string(), block);
    }

    let actual = GoldenSnapshot {
        engine_version: ENGINE_VERSION,
        seed: GOLDEN_V2_SEED,
        block_size: BLOCK_SIZE,
        stages,
    };

    let raw = include_str!("golden/engine_v2_factors.json");
    let expected: GoldenSnapshot =
        serde_json::from_str(raw).expect("Golden snapshot v2 factors JSON inválido");

    assert_eq!(expected.engine_version, 2);
    assert_eq!(expected.stages.len(), 8);
    assert_eq!(
        actual, expected,
        "A saída da trilha factors divergiu do snapshot golden v2 congelado!"
    );
}
