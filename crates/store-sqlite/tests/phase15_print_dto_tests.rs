use degrau_core::{
    CoreServices, CreateStudentInput, FixedClock, FixedSeedSource, PrintStyle, StageId, Track,
};
use degrau_store_sqlite::{init_memory_db, sqlx, SqliteStore};
use std::str::FromStr;
use std::sync::Arc;

async fn setup_services() -> (CoreServices, degrau_store_sqlite::DbPool, String) {
    let pool = init_memory_db().await.expect("init_memory_db");
    let bundle = SqliteStore::new(pool.clone()).into_bundle();
    let services = CoreServices::with_seed_and_clock(
        bundle,
        Arc::new(FixedSeedSource::stepping(41)),
        Arc::new(FixedClock::new(1_765_000_000)),
    );

    let student = services
        .create_student(&CreateStudentInput {
            name: "Lucas".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("create_student");

    let _ = services
        .setup_parent_pin("1357", "1357")
        .await
        .expect("pin");
    let unlock = services.unlock_parent_panel("1357").await.expect("unlock");
    for track in [
        Track::Factors,
        Track::Fractions,
        Track::Decimals,
        Track::Percent,
        Track::Powers,
    ] {
        services
            .set_track_unlocked(&unlock.token, &student.id, track, true)
            .await
            .expect("unlock track");
    }

    (services, pool, student.id)
}

fn assert_json_has_no_answers_or_tags(val: &serde_json::Value) {
    match val {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                assert!(
                    !matches!(
                        k.as_str(),
                        "answer"
                            | "expected_display"
                            | "error_tags"
                            | "correct"
                            | "quotient"
                            | "remainder"
                    ),
                    "DTO de impressão vazou campo proibido: '{k}'"
                );
                assert_json_has_no_answers_or_tags(v);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                assert_json_has_no_answers_or_tags(item);
            }
        }
        _ => {}
    }
}

#[tokio::test]
async fn get_worksheet_for_print_exposes_print_style_and_parts_for_practice_and_placement_without_leaking_answers(
) {
    let (services, pool, student_id) = setup_services().await;

    let cases = [
        (
            "addition.04",
            Track::Addition,
            PrintStyle::Horizontal,
            20_u8,
        ),
        ("addition.05", Track::Addition, PrintStyle::Stacked, 20_u8),
        (
            "subtraction.09",
            Track::Subtraction,
            PrintStyle::Stacked,
            20_u8,
        ),
        (
            "multiplication.07",
            Track::Multiplication,
            PrintStyle::Stacked,
            20_u8,
        ),
        (
            "division.03",
            Track::Division,
            PrintStyle::LongDivision,
            20_u8,
        ),
        ("decimals.08", Track::Decimals, PrintStyle::Stacked, 20_u8),
        ("decimals.12", Track::Decimals, PrintStyle::Stacked, 20_u8),
        ("decimals.13", Track::Decimals, PrintStyle::Stacked, 20_u8),
    ];

    let mut first_stacked_id = String::new();
    for (stage_str, track, expected_style, expected_qpp) in cases {
        let stage = StageId::from_str(stage_str).unwrap();
        let created = services
            .create_worksheets(&student_id, track, Some(stage), 1)
            .await
            .expect("create_worksheets");
        if stage_str == "addition.05" {
            first_stacked_id = created[0].worksheet_id.clone();
        }
        let printable = services
            .get_worksheet_for_print(&created[0].worksheet_id)
            .await
            .expect("get_worksheet_for_print");

        assert_eq!(printable.print_style, expected_style, "{stage_str}");
        assert_eq!(printable.questions_per_page, expected_qpp, "{stage_str}");
        for q in &printable.questions {
            if expected_style == PrintStyle::Horizontal {
                assert!(
                    q.parts.is_none(),
                    "{stage_str} horizontal deve ter parts=None"
                );
            } else {
                let parts = q.parts.as_ref().expect("parts presente");
                assert_eq!(parts.operands.len(), 2);
            }
        }

        let json = serde_json::to_value(&printable).expect("json");
        assert_json_has_no_answers_or_tags(&json);
    }

    // Compatibilidade com snapshot antigo gravado sem target_seconds (reimpressão deriva parts do prompt)
    let raw_json: String = sqlx::query_scalar("SELECT items_json FROM worksheet WHERE id = ?")
        .bind(&first_stacked_id)
        .fetch_one(&pool)
        .await
        .expect("fetch items_json");
    let mut parsed_snap: serde_json::Value = serde_json::from_str(&raw_json).expect("json");
    parsed_snap
        .as_object_mut()
        .unwrap()
        .remove("target_seconds");
    sqlx::query("UPDATE worksheet SET items_json = ? WHERE id = ?")
        .bind(serde_json::to_string(&parsed_snap).unwrap())
        .bind(&first_stacked_id)
        .execute(&pool)
        .await
        .expect("update legacy snapshot");

    let legacy_printable = services
        .get_worksheet_for_print(&first_stacked_id)
        .await
        .expect("reprint legacy snapshot");
    assert_eq!(legacy_printable.print_style, PrintStyle::Stacked);
    assert!(legacy_printable.target_minutes.is_none());
    assert!(legacy_printable.questions.iter().all(|q| q.parts.is_some()));

    // Nivelamento expõe `parts` por questão apenas nas etapas stacked/long_division,
    // sem vazar stage_id, respostas ou error_tags.
    let placement_cases = [
        (Track::Addition, 16_usize, 20_usize),
        (Track::Subtraction, 16_usize, 20_usize),
        (Track::Multiplication, 20_usize, 8_usize),
        (Track::Division, 4_usize, 16_usize),
        (Track::Decimals, 36_usize, 28_usize),
        (Track::Factors, 32_usize, 0_usize),
    ];
    for (track, expected_horizontal, expected_with_parts) in placement_cases {
        let pl = services
            .create_placement_worksheet(&student_id, track)
            .await
            .expect("create_placement_worksheet");
        let printable = services
            .get_worksheet_for_print(&pl.worksheet_id)
            .await
            .expect("get_worksheet_for_print placement");

        assert_eq!(
            printable.print_style,
            PrintStyle::Horizontal,
            "nivelamento {track} mantém print_style de cabeçalho horizontal"
        );
        assert_eq!(
            printable.questions_per_page, 20,
            "nivelamento {track} deve manter questions_per_page = 20"
        );
        let with_parts = printable
            .questions
            .iter()
            .filter(|q| q.parts.is_some())
            .count();
        let without_parts = printable.questions.len() - with_parts;
        assert_eq!(
            without_parts, expected_horizontal,
            "nivelamento {track}: contagem de questões horizontais inesperada"
        );
        assert_eq!(
            with_parts, expected_with_parts,
            "nivelamento {track}: contagem de questões armadas/chave inesperada"
        );
        if track == Track::Division {
            assert!(
                printable
                    .questions
                    .iter()
                    .filter_map(|q| q.parts.as_ref())
                    .all(|p| p.operator == "÷"),
                "nivelamento division deve usar operador ÷ nas questões com parts"
            );
        }
        let json = serde_json::to_value(&printable).expect("json");
        assert_json_has_no_answers_or_tags(&json);
    }
}
