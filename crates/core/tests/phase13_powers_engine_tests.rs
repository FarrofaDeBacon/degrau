use degrau_core::{
    check_answer, check_answer_detailed, generate_block, goal_seconds, stage_info, track_catalog,
    Answer, AnswerVerdict, IncorrectReason, Prerequisite, Question, QuestionLayout, StageId, Track,
    ENGINE_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const BLOCK_SIZE: usize = 20;
const GOLDEN_V6_SEED: u64 = 2026_1213;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct GoldenSnapshot {
    engine_version: u32,
    seed: u64,
    block_size: usize,
    stages: BTreeMap<String, Vec<Question>>,
}

/// Raiz quadrada inteira exata independente (retorna `None` se `n` não for quadrado perfeito).
fn exact_isqrt(n: i64) -> Option<i64> {
    if n < 0 {
        return None;
    }
    let mut r = (n as f64).sqrt() as i64;
    while r * r > n {
        r -= 1;
    }
    while (r + 1) * (r + 1) <= n {
        r += 1;
    }
    if r * r == n {
        Some(r)
    } else {
        None
    }
}

/// Avaliador independente por descida recursiva com precedência de operadores:
/// `expr := term ( ('+' | '−') term )*`
/// `term := factor ( '×' factor )*`
/// `factor := '√' '(' expr ')' | '√' int | int ('^' int)?`
struct ExprParser<'a> {
    chars: Vec<char>,
    pos: usize,
    _marker: std::marker::PhantomData<&'a str>,
}

impl<'a> ExprParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
            _marker: std::marker::PhantomData,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos] == ' ' {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_ws();
        self.chars.get(self.pos).copied()
    }

    fn parse_uint(&mut self) -> i64 {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.chars.len() && self.chars[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        assert!(self.pos > start, "Esperado inteiro na posição {}", self.pos);
        let s: String = self.chars[start..self.pos].iter().collect();
        s.parse::<i64>().expect("inteiro válido")
    }

    fn parse_factor(&mut self) -> i64 {
        match self.peek() {
            Some('\u{221A}') => {
                self.pos += 1;
                if self.peek() == Some('(') {
                    self.pos += 1;
                    let inner = self.parse_expr();
                    assert_eq!(self.peek(), Some(')'), "Esperado ')' após √(");
                    self.pos += 1;
                    exact_isqrt(inner)
                        .unwrap_or_else(|| panic!("Radicando não é quadrado perfeito: {inner}"))
                } else {
                    let rad = self.parse_uint();
                    exact_isqrt(rad)
                        .unwrap_or_else(|| panic!("Radicando não é quadrado perfeito: {rad}"))
                }
            }
            _ => {
                let base = self.parse_uint();
                if self.peek() == Some('^') {
                    self.pos += 1;
                    let exp = self.parse_uint();
                    assert!(exp >= 0, "Expoente negativo inesperado: {exp}");
                    base.pow(exp as u32)
                } else {
                    base
                }
            }
        }
    }

    fn parse_term(&mut self) -> i64 {
        let mut val = self.parse_factor();
        while self.peek() == Some('\u{00D7}') {
            self.pos += 1;
            let rhs = self.parse_factor();
            val *= rhs;
        }
        val
    }

    fn parse_expr(&mut self) -> i64 {
        let mut val = self.parse_term();
        while let Some(op @ ('+' | '\u{2212}')) = self.peek() {
            self.pos += 1;
            let rhs = self.parse_term();
            if op == '+' {
                val += rhs;
            } else {
                val -= rhs;
            }
        }
        val
    }

    fn eval_full(input: &'a str) -> i64 {
        let mut p = Self::new(input);
        let val = p.parse_expr();
        p.skip_ws();
        assert_eq!(
            p.pos,
            p.chars.len(),
            "Caracteres sobrando após parse de '{input}'"
        );
        val
    }
}

#[test]
fn powers_catalog_prerequisites_and_time_goals_match_spec() {
    assert_eq!(ENGINE_VERSION, 6);

    let catalog = track_catalog();
    assert_eq!(catalog.len(), 9);
    let pw = catalog
        .iter()
        .find(|info| info.track == Track::Powers)
        .expect("trilha powers no catálogo");
    assert_eq!(pw.stage_count, 12);
    assert_eq!(
        pw.prerequisites,
        vec![
            Prerequisite {
                track: Track::Multiplication,
                min_stage_index: 6,
            },
            Prerequisite {
                track: Track::Division,
                min_stage_index: 3,
            },
        ]
    );

    let expected_goals: [(u8, u32); 12] = [
        (1, 12),
        (2, 12),
        (3, 12),
        (4, 12),
        (5, 12),
        (6, 20),
        (7, 12),
        (8, 12),
        (9, 20),
        (10, 35),
        (11, 35),
        (12, 35),
    ];

    for (num, expected_initial) in expected_goals {
        let stage = StageId::new(Track::Powers, num).expect("stage");
        let info = stage_info(&stage).expect("stage_info");
        assert_eq!(
            info.initial_goal_seconds, expected_initial,
            "Meta inicial incorreta em {stage}"
        );
        assert_eq!(goal_seconds(&stage, false).expect("goal"), expected_initial);
        assert_eq!(info.floor_goal_seconds, expected_initial.div_ceil(2));
        let expected_tight = ((expected_initial * 8 + 5) / 10).max(info.floor_goal_seconds);
        assert_eq!(goal_seconds(&stage, true).expect("tight"), expected_tight);
    }
}

#[test]
fn check_answer_handles_powers_integers_and_invalid_inputs_without_panic() {
    let q_pow = Question {
        stage_id: StageId::new(Track::Powers, 1).expect("s"),
        prompt: "7^2".to_string(),
        answer: Answer::Integer(49),
        error_tags: vec!["power".to_string()],
        layout: QuestionLayout::Equation,
    };
    assert_eq!(check_answer_detailed(&q_pow, "49"), AnswerVerdict::Correct);
    assert_eq!(
        check_answer_detailed(&q_pow, "  49  "),
        AnswerVerdict::Correct
    );
    assert!(check_answer(&q_pow, "49"));

    for bad in ["", "   ", "abc", "7^2", "√49", "49,0", "49.0", "-49", "0"] {
        assert_eq!(
            check_answer_detailed(&q_pow, bad),
            AnswerVerdict::Incorrect(IncorrectReason::Wrong),
            "powers.01 deveria rejeitar '{bad}'"
        );
        assert!(!check_answer(&q_pow, bad));
    }

    let q_root = Question {
        stage_id: StageId::new(Track::Powers, 8).expect("s"),
        prompt: "√49".to_string(),
        answer: Answer::Integer(7),
        error_tags: vec!["root".to_string()],
        layout: QuestionLayout::Equation,
    };
    assert_eq!(check_answer_detailed(&q_root, "7"), AnswerVerdict::Correct);
    for bad in ["", "7,0", "√49", "7^1", "abc"] {
        assert_eq!(
            check_answer_detailed(&q_root, bad),
            AnswerVerdict::Incorrect(IncorrectReason::Wrong)
        );
    }

    // 10^6 = 1000000 (7 dígitos) deve ser aceito sem corte em 6 dígitos
    let q_10_6 = Question {
        stage_id: StageId::new(Track::Powers, 5).expect("s"),
        prompt: "10^6".to_string(),
        answer: Answer::Integer(1_000_000),
        error_tags: vec!["power".to_string()],
        layout: QuestionLayout::Equation,
    };
    assert_eq!(
        check_answer_detailed(&q_10_6, "1000000"),
        AnswerVerdict::Correct
    );
    assert_eq!(
        check_answer_detailed(&q_10_6, "100000"),
        AnswerVerdict::Incorrect(IncorrectReason::Wrong)
    );
}

#[test]
fn all_12_powers_stages_independently_validated_across_1000_seeds() {
    let small_space = |num: u8| -> Option<usize> {
        match num {
            1 | 4 | 8 => Some(9),
            2 | 9 => Some(12),
            3 => Some(6),
            5 => Some(5),
            _ => None,
        }
    };

    let mut saw_exp0_in_07 = false;
    let mut saw_exp1_in_07 = false;
    let mut saw_forms_10 = [false; 5];
    let mut saw_forms_11 = [false; 6];
    let mut saw_sum_12 = false;
    let mut saw_diff_12 = false;
    let mut saw_swapped_12 = false;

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

    for stage_num in 1..=12_u8 {
        let stage = StageId::new(Track::Powers, stage_num).expect("stage");

        for seed in 0..1000_u64 {
            let block = generate_block(&stage, seed, BLOCK_SIZE)
                .unwrap_or_else(|e| panic!("Falha em {stage} seed {seed}: {e}"));
            assert_eq!(block.len(), BLOCK_SIZE);

            if let Some(space) = small_space(stage_num) {
                for chunk in block.chunks(space) {
                    let uniq: HashSet<&str> = chunk.iter().map(|q| q.prompt.as_str()).collect();
                    assert_eq!(
                        uniq.len(),
                        chunk.len(),
                        "Rodada incompleta/repetida em {stage} seed {seed}"
                    );
                }
                for pair in block.windows(2) {
                    assert_ne!(
                        pair[0].prompt, pair[1].prompt,
                        "Questão consecutiva repetida em {stage} seed {seed}"
                    );
                }
            } else {
                let uniq: HashSet<&str> = block.iter().map(|q| q.prompt.as_str()).collect();
                assert_eq!(
                    uniq.len(),
                    BLOCK_SIZE,
                    "Repetição indevida em {stage} seed {seed}"
                );
            }

            for q in &block {
                let ctx = format!("{stage} seed {seed} prompt='{}'", q.prompt);
                assert_eq!(q.stage_id, stage);
                assert_eq!(q.layout, QuestionLayout::Equation);

                let Answer::Integer(ans) = q.answer else {
                    panic!("Resposta deve ser Answer::Integer em {ctx}");
                };
                assert!(ans > 0, "Resposta deve ser positiva em {ctx}");

                // Validação matemática independente (precedência de operadores + raiz exata)
                let eval_ans = ExprParser::eval_full(&q.prompt);
                assert_eq!(
                    ans, eval_ans,
                    "Divergência matemática independente em {ctx}: esperado {eval_ans}, obtido {ans}"
                );
                assert!(check_answer(q, &ans.to_string()));

                match stage_num {
                    1 => {
                        assert_eq!(q.error_tags, vec!["power"]);
                        let (b, e) = q.prompt.split_once('^').expect("n^2");
                        let base: i64 = b.parse().expect("base");
                        assert_eq!(e, "2");
                        assert!((2..=10).contains(&base), "base fora: {ctx}");
                    }
                    2 => {
                        assert_eq!(q.error_tags, vec!["power"]);
                        let (b, e) = q.prompt.split_once('^').expect("n^2");
                        let base: i64 = b.parse().expect("base");
                        assert_eq!(e, "2");
                        assert!(
                            [11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 25, 30].contains(&base),
                            "base fora: {ctx}"
                        );
                    }
                    3 => {
                        assert_eq!(q.error_tags, vec!["power"]);
                        let (b, e) = q.prompt.split_once('^').expect("n^3");
                        let base: i64 = b.parse().expect("base");
                        assert_eq!(e, "3");
                        assert!([2, 3, 4, 5, 6, 10].contains(&base), "base fora: {ctx}");
                    }
                    4 => {
                        assert_eq!(q.error_tags, vec!["power"]);
                        let (b, e) = q.prompt.split_once('^').expect("2^k");
                        let exp: i64 = e.parse().expect("exp");
                        assert_eq!(b, "2");
                        assert!((2..=10).contains(&exp), "exp fora: {ctx}");
                    }
                    5 => {
                        assert_eq!(q.error_tags, vec!["power"]);
                        let (b, e) = q.prompt.split_once('^').expect("10^k");
                        let exp: i64 = e.parse().expect("exp");
                        assert_eq!(b, "10");
                        assert!((2..=6).contains(&exp), "exp fora: {ctx}");
                    }
                    6 => {
                        assert_eq!(q.error_tags, vec!["power"]);
                        let (b, e) = q.prompt.split_once('^').expect("b^e");
                        let base: i64 = b.parse().expect("base");
                        let exp: i64 = e.parse().expect("exp");
                        assert!(
                            ((2..=9).contains(&base) && (exp == 3 || exp == 4))
                                || ((2..=4).contains(&base) && (exp == 5 || exp == 6)),
                            "par (base, exp) fora da faixa em {ctx}"
                        );
                        assert!(ans <= 10_000, "resultado > 10000 em {ctx}");
                    }
                    7 => {
                        assert_eq!(q.error_tags, vec!["power"]);
                        let (b, e) = q.prompt.split_once('^').expect("n^0 ou n^1");
                        let base: i64 = b.parse().expect("base");
                        assert!((2..=99).contains(&base), "base fora: {ctx}");
                        if e == "1" {
                            saw_exp1_in_07 = true;
                            assert_eq!(ans, base);
                        } else if e == "0" {
                            saw_exp0_in_07 = true;
                            assert_eq!(ans, 1);
                        } else {
                            panic!("expoente inválido em powers.07: {ctx}");
                        }
                    }
                    8 => {
                        assert_eq!(q.error_tags, vec!["root"]);
                        let rad: i64 = q
                            .prompt
                            .strip_prefix('\u{221A}')
                            .expect("√")
                            .parse()
                            .expect("rad");
                        assert!((2..=10).contains(&ans));
                        assert_eq!(rad, ans * ans);
                    }
                    9 => {
                        assert_eq!(q.error_tags, vec!["root"]);
                        let rad: i64 = q
                            .prompt
                            .strip_prefix('\u{221A}')
                            .expect("√")
                            .parse()
                            .expect("rad");
                        assert!([11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 25, 30].contains(&ans));
                        assert_eq!(rad, ans * ans);
                    }
                    10 => {
                        assert_eq!(q.error_tags, vec!["power", "order_ops"]);
                        if let Some((l, r)) = q.prompt.split_once(" + ") {
                            if l.contains('^') && r.contains('^') {
                                saw_forms_10[4] = true;
                            } else {
                                let n: i64 = l.parse().expect("n");
                                assert!((2..=30).contains(&n));
                                saw_forms_10[0] = true;
                            }
                        } else if let Some((l, r)) = q.prompt.split_once(" \u{2212} ") {
                            if l.contains('^') {
                                let n: i64 = r.parse().expect("n");
                                assert!((2..=30).contains(&n));
                                saw_forms_10[2] = true;
                            } else {
                                let n: i64 = l.parse().expect("n");
                                assert!((2..=30).contains(&n));
                                saw_forms_10[1] = true;
                            }
                        } else if let Some((l, r)) = q.prompt.split_once(" \u{00D7} ") {
                            let n: i64 = l.parse().expect("n");
                            assert!((2..=9).contains(&n));
                            assert!(r.contains('^'));
                            saw_forms_10[3] = true;
                        } else {
                            panic!("Forma inesperada em powers.10: {ctx}");
                        }
                    }
                    11 => {
                        assert_eq!(q.error_tags, vec!["root", "order_ops"]);
                        if let Some((l, r)) = q.prompt.split_once(" + ") {
                            if l.starts_with('\u{221A}') && r.starts_with('\u{221A}') {
                                saw_forms_11[0] = true;
                            } else {
                                let n: i64 = l.parse().expect("n");
                                assert!((2..=20).contains(&n));
                                assert!(r.starts_with('\u{221A}'));
                                saw_forms_11[4] = true;
                            }
                        } else if let Some((l, r)) = q.prompt.split_once(" \u{2212} ") {
                            if l.starts_with('\u{221A}') && r.starts_with('\u{221A}') {
                                saw_forms_11[1] = true;
                            } else {
                                let n: i64 = l.parse().expect("n");
                                assert!((2..=20).contains(&n));
                                assert!(r.starts_with('\u{221A}'));
                                saw_forms_11[5] = true;
                            }
                        } else if let Some((l, r)) = q.prompt.split_once(" \u{00D7} ") {
                            if l.starts_with('\u{221A}') {
                                let n: i64 = r.parse().expect("n");
                                assert!((2..=9).contains(&n));
                                saw_forms_11[3] = true;
                            } else {
                                let n: i64 = l.parse().expect("n");
                                assert!((2..=9).contains(&n));
                                assert!(r.starts_with('\u{221A}'));
                                saw_forms_11[2] = true;
                            }
                        } else {
                            panic!("Forma inesperada em powers.11: {ctx}");
                        }
                    }
                    12 => {
                        assert_eq!(q.error_tags, vec!["root", "pythagoras"]);
                        let inner = q
                            .prompt
                            .strip_prefix("\u{221A}(")
                            .and_then(|s| s.strip_suffix(')'))
                            .expect("√(...)");
                        if let Some((l, r)) = inner.split_once(" + ") {
                            let x: i64 = l.strip_suffix("^2").expect("x^2").parse().expect("x");
                            let y: i64 = r.strip_suffix("^2").expect("y^2").parse().expect("y");
                            let valid = TRIPLES.iter().any(|&(a, b, c)| {
                                ((a == x && b == y) || (a == y && b == x)) && c == ans
                            });
                            assert!(valid, "Tripla inválida em {ctx}");
                            saw_sum_12 = true;
                            if x > y {
                                saw_swapped_12 = true;
                            }
                        } else if let Some((l, r)) = inner.split_once(" \u{2212} ") {
                            let c_val: i64 = l.strip_suffix("^2").expect("c^2").parse().expect("c");
                            let a_val: i64 = r.strip_suffix("^2").expect("a^2").parse().expect("a");
                            let valid = TRIPLES
                                .iter()
                                .any(|&(a, b, c)| c == c_val && a == a_val && b == ans);
                            assert!(valid, "Tripla inválida em {ctx}");
                            saw_diff_12 = true;
                        } else {
                            panic!("Forma inesperada em powers.12: {ctx}");
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }

        // Determinismo e variação por seed
        let b0 = generate_block(&stage, 42, BLOCK_SIZE).expect("b0");
        let b0_rep = generate_block(&stage, 42, BLOCK_SIZE).expect("b0 rep");
        let b1 = generate_block(&stage, 43, BLOCK_SIZE).expect("b1");
        assert_eq!(b0, b0_rep, "Determinismo falhou em {stage}");
        assert_ne!(b0, b1, "Seeds distintas devem variar em {stage}");
    }

    assert!(
        saw_exp0_in_07 && saw_exp1_in_07,
        "powers.07 deve gerar ^0 e ^1"
    );
    assert!(
        saw_forms_10.iter().all(|&f| f),
        "powers.10 deve gerar todas as 5 formas: {saw_forms_10:?}"
    );
    assert!(
        saw_forms_11.iter().all(|&f| f),
        "powers.11 deve gerar todas as 6 formas: {saw_forms_11:?}"
    );
    assert!(
        saw_sum_12 && saw_diff_12 && saw_swapped_12,
        "powers.12 deve gerar soma (com ordem aleatória) e subtração"
    );
}

#[test]
fn golden_snapshot_matches_engine_v6_powers_output() {
    let mut stages = BTreeMap::new();
    for num in 1..=12_u8 {
        let stage = StageId::new(Track::Powers, num).expect("powers stage");
        let block = generate_block(&stage, GOLDEN_V6_SEED, BLOCK_SIZE).expect("powers block");
        stages.insert(stage.to_string(), block);
    }

    let actual = GoldenSnapshot {
        engine_version: ENGINE_VERSION,
        seed: GOLDEN_V6_SEED,
        block_size: BLOCK_SIZE,
        stages,
    };

    if std::env::var("WRITE_GOLDEN_V6").as_deref() == Ok("1") {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/golden/engine_v6_powers.json"
        );
        let serialized = serde_json::to_string_pretty(&actual).expect("serialize golden v6");
        std::fs::write(path, format!("{serialized}\n")).expect("write golden v6");
        return;
    }

    let raw = include_str!("golden/engine_v6_powers.json");
    let expected: GoldenSnapshot =
        serde_json::from_str(raw).expect("Golden snapshot v6 powers JSON inválido");

    assert_eq!(expected.engine_version, 6);
    assert_eq!(expected.seed, GOLDEN_V6_SEED);
    assert_eq!(ENGINE_VERSION, 6);
    assert_eq!(expected.stages.len(), 12);
    assert_eq!(
        actual, expected,
        "A saída da trilha powers divergiu do snapshot golden v6 congelado!"
    );
}
