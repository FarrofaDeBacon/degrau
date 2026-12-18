use degrau_core::{
    pdf_file_name, placement_grading_setting_key, CoreError, CoreServices, CreateStudentInput,
    FixedClock, FixedSeedSource, GradeAnswerItem, GradeMarkItem, GradeSubmission, PdfExportKind,
    StageId, StoredPlacementGrading, Track, WorksheetKind, SETTING_PDF_EXPORT_DIR,
};
use degrau_store_sqlite::{
    apply_pending_restore, close_db_pool, init_db, init_memory_db, sqlx, SqliteStore,
};
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

const DAY0_NOON: i64 = 1_796_256_000 + 15 * 3600;
const WINDOWS_FORBIDDEN_FILENAME_CHARS: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("degrau_{prefix}_{}", Uuid::now_v7()));
        std::fs::create_dir_all(&path).expect("criar temp_dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

async fn make_memory_env(
    seed: u64,
) -> (CoreServices, Arc<FixedClock>, degrau_store_sqlite::DbPool) {
    let pool = init_memory_db().await.expect("init_memory_db");
    let bundle = SqliteStore::new(pool.clone()).into_bundle();
    let clock = Arc::new(FixedClock::new(DAY0_NOON));
    let services = CoreServices::with_seed_and_clock(
        bundle,
        Arc::new(FixedSeedSource::stepping(seed)),
        clock.clone(),
    );
    (services, clock, pool)
}

#[test]
fn pdf_file_name_covers_all_9_tracks_all_stages_placements_answer_keys_and_windows_safety() {
    let expected_slugs: &[(Track, &str)] = &[
        (Track::Addition, "Soma"),
        (Track::Subtraction, "Subtracao"),
        (Track::Multiplication, "Multiplicacao"),
        (Track::Division, "Divisao"),
        (Track::Factors, "Multiplos-e-Divisores"),
        (Track::Fractions, "Fracoes"),
        (Track::Decimals, "Decimais"),
        (Track::Percent, "Porcentagem"),
        (Track::Powers, "Potencias-e-Raizes"),
    ];
    assert_eq!(expected_slugs.len(), 9);

    // Exemplos explícitos do pedido
    let add05 = StageId::new(Track::Addition, 5).expect("add.05");
    assert_eq!(
        pdf_file_name(
            WorksheetKind::Practice,
            Track::Addition,
            Some(&add05),
            "F-0012",
            PdfExportKind::Sheet,
        ),
        "Soma_Nivel05_F-0012.pdf"
    );
    assert_eq!(
        pdf_file_name(
            WorksheetKind::Practice,
            Track::Addition,
            Some(&add05),
            "F-0012",
            PdfExportKind::AnswerKey,
        ),
        "Soma_Nivel05_F-0012_Gabarito.pdf"
    );
    assert_eq!(
        pdf_file_name(
            WorksheetKind::Placement,
            Track::Fractions,
            None,
            "F-0094",
            PdfExportKind::Sheet,
        ),
        "Nivelamento_Fracoes_F-0094.pdf"
    );
    assert_eq!(
        pdf_file_name(
            WorksheetKind::Placement,
            Track::Fractions,
            None,
            "F-0094",
            PdfExportKind::AnswerKey,
        ),
        "Nivelamento_Fracoes_F-0094_Gabarito.pdf"
    );

    // Varredura completa: todas as 9 trilhas × etapas 01..max + nivelamento + gabarito (212 nomes)
    let mut total_checked = 0usize;
    for &(track, slug) in expected_slugs {
        for num in 1..=track.stage_count() {
            let stg = StageId::new(track, num).expect("valid stage");
            for (kind, suffix) in [
                (PdfExportKind::Sheet, ""),
                (PdfExportKind::AnswerKey, "_Gabarito"),
            ] {
                let name =
                    pdf_file_name(WorksheetKind::Practice, track, Some(&stg), "F-0007", kind);
                let expected = format!("{slug}_Nivel{num:02}_F-0007{suffix}.pdf");
                assert_eq!(name, expected);
                assert!(name.is_ascii(), "Nome deve ser ASCII puro: {name}");
                assert!(!name.contains(' '), "Nome não pode conter espaços: {name}");
                assert!(
                    !name
                        .chars()
                        .any(|c| WINDOWS_FORBIDDEN_FILENAME_CHARS.contains(&c)),
                    "Nome contém caractere proibido no Windows: {name}"
                );
                total_checked += 1;
            }
        }

        for (kind, suffix) in [
            (PdfExportKind::Sheet, ""),
            (PdfExportKind::AnswerKey, "_Gabarito"),
        ] {
            let name = pdf_file_name(WorksheetKind::Placement, track, None, "F-0042", kind);
            let expected = format!("Nivelamento_{slug}_F-0042{suffix}.pdf");
            assert_eq!(name, expected);
            assert!(name.is_ascii());
            assert!(!name.contains(' '));
            assert!(!name
                .chars()
                .any(|c| WINDOWS_FORBIDDEN_FILENAME_CHARS.contains(&c)));
            total_checked += 1;
        }
    }
    assert_eq!(total_checked, 97 * 2 + 9 * 2);
}

#[tokio::test]
async fn placement_grading_with_and_without_total_seconds_and_legacy_json_compat() {
    let (services, clock, pool) = make_memory_env(1801).await;
    let student_a = services
        .create_student(&CreateStudentInput {
            name: "Bernardo".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("student_a");
    let student_b = services
        .create_student(&CreateStudentInput {
            name: "Helena".to_string(),
            birth_year: Some(2016),
        })
        .await
        .expect("student_b");

    // 1. Nivelamento COM total_seconds opcional (745 s) vs SEM total_seconds (None) -> MESMA etapa!
    let ws_with_time = services
        .create_placement_worksheet(&student_a.id, Track::Addition)
        .await
        .expect("ws_with_time");
    let ws_without_time = services
        .create_placement_worksheet(&student_b.id, Track::Addition)
        .await
        .expect("ws_without_time");

    let marks: Vec<GradeMarkItem> = (1..=36_u32)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos <= 12, // 3 etapas dominadas -> placed addition.02
            not_done: pos > 14,
        })
        .collect();

    // Tempo inválido (0 ou > 7200) é recusado
    let err_zero = services
        .grade_placement_worksheet_with_time(
            &student_a.id,
            &ws_with_time.worksheet_id,
            &GradeSubmission::Marks {
                marks: marks.clone(),
            },
            Some(0),
        )
        .await
        .expect_err("zero must fail");
    assert!(matches!(err_zero, CoreError::Validation(_)));

    let err_huge = services
        .grade_placement_worksheet_with_time(
            &student_a.id,
            &ws_with_time.worksheet_id,
            &GradeSubmission::Marks {
                marks: marks.clone(),
            },
            Some(7201),
        )
        .await
        .expect_err("7201 must fail");
    assert!(matches!(err_huge, CoreError::Validation(_)));

    let res_with = services
        .grade_placement_worksheet_with_time(
            &student_a.id,
            &ws_with_time.worksheet_id,
            &GradeSubmission::Marks {
                marks: marks.clone(),
            },
            Some(745),
        )
        .await
        .expect("grade with time");

    clock.advance_seconds(60);
    let res_without = services
        .grade_placement_worksheet_with_time(
            &student_b.id,
            &ws_without_time.worksheet_id,
            &GradeSubmission::Marks { marks },
            None,
        )
        .await
        .expect("grade without time");

    assert_eq!(res_with.placed_stage, res_without.placed_stage);
    assert_eq!(res_with.last_mastered, res_without.last_mastered);

    let detail_with = services
        .get_placement_result(&ws_with_time.worksheet_id)
        .await
        .expect("detail with");
    assert_eq!(detail_with.total_seconds, Some(745));
    assert!(detail_with.details_available);

    let detail_without = services
        .get_placement_result(&ws_without_time.worksheet_id)
        .await
        .expect("detail without");
    assert_eq!(detail_without.total_seconds, None);
    assert!(detail_without.details_available);

    // 2. Compatibilidade com JSON antigo de placement_grading gravado ANTES do campo total_seconds
    let key_old = placement_grading_setting_key(&ws_without_time.worksheet_id);
    let legacy_json = r#"{"mode":"marks","graded_at":"2026-12-10T12:00:00Z","items":[{"position":1,"status":"correct"}]}"#;
    let parsed_legacy: StoredPlacementGrading =
        serde_json::from_str(legacy_json).expect("legacy json parses");
    assert_eq!(parsed_legacy.total_seconds, None);

    sqlx::query("UPDATE setting SET setting_value = ?1 WHERE setting_key = ?2")
        .bind(legacy_json)
        .bind(&key_old)
        .execute(&pool)
        .await
        .expect("write legacy json");
    let detail_legacy = services
        .get_placement_result(&ws_without_time.worksheet_id)
        .await
        .expect("detail legacy");
    assert!(detail_legacy.details_available);
    assert_eq!(detail_legacy.total_seconds, None);
}

#[tokio::test]
async fn plan_pdf_export_never_includes_student_name_and_backup_preserves_pdf_dir_and_placement_time(
) {
    let dir = TempDirGuard::new("pdf_export_backup");
    let db_path = dir.path.join("degrau.db");
    let backup_path = dir.path.join("backup.db");

    let expected_folder = r"C:\PastaFamilia\PDFsDegrau";
    let student_secret_name = "BernardoSentinela";
    let ws_placement_id;

    {
        let pool = init_db(&db_path).await.expect("init_db");
        let bundle = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
        let services = CoreServices::with_seed_and_clock(
            bundle,
            Arc::new(FixedSeedSource::stepping(1802)),
            Arc::new(FixedClock::new(DAY0_NOON)),
        );

        assert_eq!(
            services.get_pdf_export_folder().await.expect("get unset"),
            None
        );
        let saved = services
            .set_pdf_export_folder(expected_folder)
            .await
            .expect("set folder");
        assert_eq!(saved, expected_folder);
        assert_eq!(
            services.get_pdf_export_folder().await.expect("get set"),
            Some(expected_folder.to_string())
        );

        let student = services
            .create_student(&CreateStudentInput {
                name: student_secret_name.to_string(),
                birth_year: Some(2016),
            })
            .await
            .expect("create student");

        let practice = services
            .create_worksheets(
                &student.id,
                Track::Division,
                Some(StageId::new(Track::Division, 3).expect("div.03")),
                1,
            )
            .await
            .expect("create div.03");
        let placement = services
            .create_placement_worksheet(&student.id, Track::Addition)
            .await
            .expect("create placement");
        ws_placement_id = placement.worksheet_id.clone();

        // plan_pdf_export devolve nomes sem o nome do aluno
        let plan_sheet = services
            .plan_pdf_export(
                &[
                    practice[0].worksheet_id.clone(),
                    placement.worksheet_id.clone(),
                ],
                PdfExportKind::Sheet,
            )
            .await
            .expect("plan sheet");
        assert_eq!(plan_sheet.len(), 2);
        assert_eq!(plan_sheet[0].1, "Divisao_Nivel03_F-0001.pdf");
        assert_eq!(plan_sheet[1].1, "Nivelamento_Soma_F-0002.pdf");
        for (_, name) in &plan_sheet {
            assert!(!name.contains(student_secret_name));
        }

        let plan_key = services
            .plan_pdf_export(
                &[practice[0].worksheet_id.clone()],
                PdfExportKind::AnswerKey,
            )
            .await
            .expect("plan key");
        assert_eq!(plan_key[0].1, "Divisao_Nivel03_F-0001_Gabarito.pdf");

        // Erros tipados em plan_pdf_export
        assert!(matches!(
            services.plan_pdf_export(&[], PdfExportKind::Sheet).await,
            Err(CoreError::Validation(_))
        ));
        assert!(matches!(
            services
                .plan_pdf_export(&["ws-inexistente".to_string()], PdfExportKind::Sheet)
                .await,
            Err(CoreError::NotFound(_))
        ));

        // Corrige nivelamento com tempo opcional (512 s)
        let key = services
            .get_answer_key(&ws_placement_id)
            .await
            .expect("key");
        let answers: Vec<GradeAnswerItem> = key
            .items
            .iter()
            .map(|it| GradeAnswerItem {
                position: it.position,
                given_answer: if it.position <= 4 {
                    it.expected_display.clone()
                } else {
                    String::new()
                },
            })
            .collect();
        services
            .grade_placement_worksheet_with_time(
                &student.id,
                &ws_placement_id,
                &GradeSubmission::Answers { answers },
                Some(512),
            )
            .await
            .expect("grade with time");

        services
            .export_backup_to(&backup_path)
            .await
            .expect("export backup");

        // Apaga settings no banco atual antes de restaurar
        sqlx::query("DELETE FROM setting WHERE setting_key IN (?1, ?2)")
            .bind(SETTING_PDF_EXPORT_DIR)
            .bind(placement_grading_setting_key(&ws_placement_id))
            .execute(&pool)
            .await
            .expect("delete settings");

        let candidate = services
            .register_restore_candidate(backup_path.clone())
            .await
            .expect("candidate");
        services
            .stage_restore_from_token(&candidate.token)
            .await
            .expect("stage");

        close_db_pool(&pool).await;
    }

    let outcome = apply_pending_restore(&db_path)
        .await
        .expect("apply_pending_restore");
    assert!(matches!(outcome, degrau_core::RestoreOutcome::Applied));

    let pool2 = init_db(&db_path).await.expect("reopen");
    let bundle2 = SqliteStore::with_db_path(pool2.clone(), db_path.clone()).into_bundle();
    let services2 = CoreServices::with_seed_and_clock(
        bundle2,
        Arc::new(FixedSeedSource::stepping(1802)),
        Arc::new(FixedClock::new(DAY0_NOON)),
    );

    assert_eq!(
        services2
            .get_pdf_export_folder()
            .await
            .expect("get restored folder"),
        Some(expected_folder.to_string())
    );
    let restored_detail = services2
        .get_placement_result(&ws_placement_id)
        .await
        .expect("restored placement detail");
    assert_eq!(restored_detail.total_seconds, Some(512));

    close_db_pool(&pool2).await;
}
