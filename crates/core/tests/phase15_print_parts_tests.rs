use degrau_core::{
    generate_block, print_parts, stage_aligns_decimal_comma, stage_print_style,
    stage_questions_per_page, track_catalog, PrintStyle, StageId, Track,
};
use std::collections::HashSet;

fn digit_count(s: &str) -> usize {
    s.bytes().filter(|b| b.is_ascii_digit()).count()
}

fn expected_style_for_stage(stage: &StageId) -> PrintStyle {
    match (stage.track, stage.number) {
        (Track::Addition, 5..=9) => PrintStyle::Stacked,
        (Track::Subtraction, 5..=9) => PrintStyle::Stacked,
        (Track::Multiplication, 6..=7) => PrintStyle::Stacked,
        (Track::Division, 2..=5) => PrintStyle::LongDivision,
        (Track::Decimals, 5..=9 | 12..=13) => PrintStyle::Stacked,
        _ => PrintStyle::Horizontal,
    }
}

#[test]
fn catalog_exposes_print_style_for_all_97_stages_with_exact_mapping() {
    let catalog = track_catalog();
    let mut seen = HashSet::new();
    let mut stacked_count = 0usize;
    let mut long_div_count = 0usize;
    let mut horizontal_count = 0usize;

    for track_info in &catalog {
        assert_eq!(
            track_info.stages.len(),
            usize::from(track_info.stage_count),
            "Trilha {} deve expor print_style para todas as etapas",
            track_info.track
        );
        for entry in &track_info.stages {
            assert!(
                seen.insert(entry.stage_id.clone()),
                "Etapa duplicada no catálogo: {}",
                entry.stage_id
            );
            let expected = expected_style_for_stage(&entry.stage_id);
            assert_eq!(
                entry.print_style, expected,
                "print_style divergente em {}",
                entry.stage_id
            );
            assert_eq!(stage_print_style(&entry.stage_id), expected);
            let expected_qpp = if matches!(
                (entry.stage_id.track, entry.stage_id.number),
                (Track::Multiplication, 7) | (Track::Decimals, 13)
            ) {
                6
            } else {
                10
            };
            assert_eq!(
                entry.questions_per_page, expected_qpp,
                "questions_per_page divergente em {}",
                entry.stage_id
            );
            assert_eq!(stage_questions_per_page(&entry.stage_id), expected_qpp);

            match entry.print_style {
                PrintStyle::Stacked => stacked_count += 1,
                PrintStyle::LongDivision => long_div_count += 1,
                PrintStyle::Horizontal => horizontal_count += 1,
            }
        }
    }

    assert_eq!(seen.len(), 97);
    assert_eq!(stacked_count, 19);
    assert_eq!(long_div_count, 4);
    assert_eq!(horizontal_count, 74);

    // Conferência específica de alinhamento de vírgula em decimals
    for n in 1..=16_u8 {
        let stage = StageId::new(Track::Decimals, n).unwrap();
        let aligns = stage_aligns_decimal_comma(&stage);
        assert_eq!(aligns, (5..=9).contains(&n), "decimals.{n:02}");
    }
}

#[test]
fn print_parts_exhaustive_1000_seeds_for_all_stacked_and_long_division_stages() {
    let all_stages = StageId::all();
    let non_horizontal: Vec<StageId> = all_stages
        .iter()
        .filter(|s| stage_print_style(s) != PrintStyle::Horizontal)
        .cloned()
        .collect();
    assert_eq!(non_horizontal.len(), 23);

    for stage in &non_horizontal {
        let style = stage_print_style(stage);
        let stage_str = stage.to_string();

        for seed in 1_u64..=1000 {
            let block = generate_block(stage, seed, 20).expect("bloco válido");
            assert_eq!(block.len(), 20);

            for q in &block {
                let parts = print_parts(&stage_str, &q.prompt).unwrap_or_else(|| {
                    panic!(
                        "print_parts retornou None em {stage_str} seed={seed} prompt='{}'",
                        q.prompt
                    )
                });
                assert_eq!(parts.operands.len(), 2, "{stage_str} prompt='{}'", q.prompt);

                let a = &parts.operands[0];
                let b = &parts.operands[1];
                let direct = format!("{a} {} {b}", parts.operator);
                let swapped = format!("{b} {} {a}", parts.operator);

                match style {
                    PrintStyle::LongDivision => {
                        assert_eq!(parts.operator, "÷", "{stage_str}");
                        assert_eq!(
                            direct, q.prompt,
                            "round-trip long_division falhou em {stage_str} seed={seed}"
                        );
                    }
                    PrintStyle::Stacked => {
                        assert!(
                            matches!(parts.operator.as_str(), "+" | "−" | "×"),
                            "operador inválido '{}' em {stage_str}",
                            parts.operator
                        );
                        if parts.operator == "−" {
                            // Em subtração, o minuendo fica SEMPRE em cima
                            assert_eq!(
                                direct, q.prompt,
                                "minuendo deve permanecer em cima em {stage_str} seed={seed}"
                            );
                        } else {
                            // Em + e ×, o operando com mais algarismos fica em cima (empate: ordem do prompt)
                            assert!(
                                digit_count(a) >= digit_count(b),
                                "operando de cima deve ter >= algarismos em {stage_str}: a='{a}', b='{b}'"
                            );
                            if digit_count(a) == digit_count(b) {
                                assert_eq!(
                                    direct, q.prompt,
                                    "empate deve manter ordem do prompt em {stage_str}: '{}'",
                                    q.prompt
                                );
                            } else {
                                assert!(
                                    direct == q.prompt || swapped == q.prompt,
                                    "round-trip falhou em {stage_str}: prompt='{}' parts={:?}",
                                    q.prompt,
                                    parts
                                );
                            }
                        }
                    }
                    PrintStyle::Horizontal => unreachable!(),
                }
            }
        }
    }
}

#[test]
fn print_parts_returns_none_for_all_horizontal_stages_and_invalid_inputs() {
    let horizontal_stages: Vec<StageId> = StageId::all()
        .into_iter()
        .filter(|s| stage_print_style(s) == PrintStyle::Horizontal)
        .collect();
    assert_eq!(horizontal_stages.len(), 74);

    for stage in &horizontal_stages {
        let stage_str = stage.to_string();
        let block = generate_block(stage, 42, 5).expect("bloco horizontal");
        for q in &block {
            assert!(
                print_parts(&stage_str, &q.prompt).is_none(),
                "etapa horizontal {stage_str} deve retornar None para '{}'",
                q.prompt
            );
        }
    }

    assert!(print_parts("invalid.01", "12 + 34").is_none());
    assert!(print_parts("addition.05", "sem operador").is_none());
}
