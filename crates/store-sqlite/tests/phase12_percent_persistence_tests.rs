use degrau_core::{
    AnswerKind, CoreServices, CreateStudentInput, FixedClock, FixedSeedSource, GradeAnswerItem,
    GradeMarkItem, GradeSubmission, IncorrectReason, Outcome, Prerequisite, ProgressStore,
    QuestionLayout, StageId, StudentProgressRecord, SubmittedAnswerInput, Track, TrackUnlockReason,
};
use degrau_store_sqlite::{apply_pending_restore, init_db, stage_pending_restore, SqliteStore};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

const TZ_SP: i32 = -180;
const BASE_UNIX: i64 = 1_765_100_000;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("degrau_p12_{prefix}_{}", Uuid::now_v7()));
        std::fs::create_dir_all(&path).expect("criar diretório temporário");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

async fn setup_services(dir: &Path) -> (CoreServices, sqlx::SqlitePool, PathBuf) {
    let db_path = dir.join("degrau.db");
    let pool = init_db(&db_path).await.expect("init_db");
    let store = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
    let services = CoreServices::with_seed_and_clock(
        store,
        Arc::new(FixedSeedSource::stepping(501)),
        Arc::new(FixedClock::new(BASE_UNIX)),
    );
    (services, pool, db_path)
}

async fn set_progress(pool: &sqlx::SqlitePool, student_id: &str, track: Track, stage_num: u8) {
    let store = SqliteStore::new(pool.clone());
    let ts = "2026-12-07T02:00:00Z";
    store
        .upsert(&StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student_id.to_string(),
            track,
            current_stage_id: StageId::new(track, stage_num).expect("stage"),
            consecutive_approvals: 0,
            time_goal_tightened: false,
            placed_by_placement: false,
            created_at: ts.to_string(),
            updated_at: ts.to_string(),
            deleted_at: None,
        })
        .await
        .expect("upsert progress");
}

#[tokio::test]
async fn percent_prerequisites_all_four_guards_and_manual_unlock() {
    let guard = TempDirGuard::new("prereqs");
    let (services, pool, _) = setup_services(guard.path()).await;

    let catalog = services.list_track_catalog();
    assert_eq!(catalog.len(), 9);
    let pct_info = catalog
        .iter()
        .find(|t| t.track == Track::Percent)
        .expect("percent in catalog");
    assert_eq!(pct_info.stage_count, 15);
    assert_eq!(
        pct_info.prerequisites,
        vec![
            Prerequisite {
                track: Track::Decimals,
                min_stage_index: 3,
            },
            Prerequisite {
                track: Track::Fractions,
                min_stage_index: 3,
            },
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

    let student = services
        .create_student(&CreateStudentInput {
            name: "Helena".to_string(),
            birth_year: Some(2015),
        })
        .await
        .expect("create student");

    // 1. Inicialmente bloqueada em todos os 4 pontos de entrada
    let st0 = services
        .get_track_status(&student.id)
        .await
        .expect("status")
        .into_iter()
        .find(|s| s.track == Track::Percent)
        .expect("percent");
    assert!(!st0.unlocked);
    assert_eq!(st0.reason, TrackUnlockReason::Locked);
    assert_eq!(st0.missing.len(), 4);

    assert!(services
        .start_block(&student.id, Track::Percent, TZ_SP)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .start_placement(&student.id, Track::Percent)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .create_worksheets(&student.id, Track::Percent, None, 1)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .create_placement_worksheet(&student.id, Track::Percent)
        .await
        .unwrap_err()
        .is_track_locked());

    // 2. Pré-requisitos parciais (falta decimals >= 3) continuam bloqueando
    set_progress(&pool, &student.id, Track::Decimals, 2).await;
    set_progress(&pool, &student.id, Track::Fractions, 3).await;
    set_progress(&pool, &student.id, Track::Multiplication, 6).await;
    set_progress(&pool, &student.id, Track::Division, 3).await;

    let st_partial = services
        .get_track_status(&student.id)
        .await
        .expect("partial")
        .into_iter()
        .find(|s| s.track == Track::Percent)
        .expect("percent");
    assert!(!st_partial.unlocked);
    assert_eq!(st_partial.missing.len(), 1);
    assert_eq!(st_partial.missing[0].track, Track::Decimals);

    // 3. Liberação manual pelo painel destrava
    services
        .setup_parent_pin("2468", "2468")
        .await
        .expect("setup pin");
    let token = services
        .unlock_parent_panel("2468")
        .await
        .expect("unlock")
        .token;
    let manual = services
        .set_track_unlocked(&token, &student.id, Track::Percent, true)
        .await
        .expect("manual unlock");
    assert!(manual.unlocked);
    assert_eq!(manual.reason, TrackUnlockReason::ParentUnlocked);

    let started = services
        .start_block(&student.id, Track::Percent, TZ_SP)
        .await
        .expect("start percent.01");
    assert_eq!(started.stage_id.to_string(), "percent.01");
    assert_eq!(started.questions[0].layout, QuestionLayout::Equation);
    assert_eq!(started.questions[0].answer_kind, AnswerKind::Decimal);

    // 4. Revogar liberação manual e cumprir decimals.03 libera por PrerequisiteMet
    services
        .set_track_unlocked(&token, &student.id, Track::Percent, false)
        .await
        .expect("relock");
    set_progress(&pool, &student.id, Track::Decimals, 3).await;

    let st_met = services
        .get_track_status(&student.id)
        .await
        .expect("met")
        .into_iter()
        .find(|s| s.track == Track::Percent)
        .expect("percent");
    assert!(st_met.unlocked);
    assert_eq!(st_met.reason, TrackUnlockReason::PrerequisiteMet);
    assert!(st_met.missing.is_empty());

    pool.close().await;
}

#[tokio::test]
async fn percent_screen_paper_answers_and_marks_panel_tags_and_backup_roundtrip() {
    let guard = TempDirGuard::new("full_flow");
    let (services, pool, _) = setup_services(guard.path()).await;

    let student = services
        .create_student(&CreateStudentInput {
            name: "Gabriel".to_string(),
            birth_year: Some(2014),
        })
        .await
        .expect("create student");

    services
        .setup_parent_pin("1357", "1357")
        .await
        .expect("pin");
    let token = services
        .unlock_parent_panel("1357")
        .await
        .expect("unlock")
        .token;
    services
        .set_track_unlocked(&token, &student.id, Track::Percent, true)
        .await
        .expect("unlock percent");

    // 1. Modo Tela em percent.03: fração não simplificada grava NotSimplified + tag not_simplified
    set_progress(&pool, &student.id, Track::Percent, 3).await;
    let started03 = services
        .start_block(&student.id, Track::Percent, TZ_SP)
        .await
        .expect("start percent.03");
    assert_eq!(started03.stage_id.to_string(), "percent.03");
    assert_eq!(started03.questions[0].answer_kind, AnswerKind::Fraction);

    let answers03: Vec<SubmittedAnswerInput> = started03
        .questions
        .iter()
        .map(|q| {
            let p: i64 = q
                .prompt
                .strip_suffix('%')
                .expect("prompt termina com %")
                .parse()
                .expect("parse p");
            // Na questão 1, envia p/100 sem simplificar => NotSimplified
            let given = if q.position == 1 {
                format!("{p}/100")
            } else {
                degrau_core::canonical(p, 100)
                    .expect("canonical")
                    .to_string()
            };
            SubmittedAnswerInput {
                position: q.position,
                given_answer: given,
                elapsed_ms: 4_000,
            }
        })
        .collect();
    let submitted03 = services
        .submit_block(&started03.block_id, &answers03)
        .await
        .expect("submit percent.03");
    assert_eq!(submitted03.evaluation.accuracy_percent, 95);
    assert_eq!(submitted03.evaluation.outcome, Outcome::Advance);
    assert_eq!(submitted03.review.len(), 1);
    assert_eq!(
        submitted03.review[0].reason,
        Some(IncorrectReason::NotSimplified)
    );

    // Painel já agrega percent_convert e not_simplified após percent.03
    let early_errors = services
        .get_common_errors(&token, &student.id, 30, TZ_SP)
        .await
        .expect("early common errors");
    let early_tags: Vec<&str> = early_errors
        .top_tags
        .iter()
        .map(|entry| entry.tag.as_str())
        .collect();
    assert!(early_tags.contains(&"percent_convert"));
    assert!(early_tags.contains(&"not_simplified"));

    // 2. Folha em percent.04 (blank/integer): reimpressão idêntica + correção no modo answers
    let ws04_list = services
        .create_worksheets(&student.id, Track::Percent, None, 1)
        .await
        .expect("create ws04");
    assert_eq!(ws04_list.len(), 1);
    let ws04_id = ws04_list[0].worksheet_id.clone();

    let print_a = services
        .get_worksheet_for_print(&ws04_id)
        .await
        .expect("print a");
    let print_b = services
        .get_worksheet_for_print(&ws04_id)
        .await
        .expect("print b");
    assert_eq!(print_a.questions, print_b.questions);
    assert_eq!(
        print_a
            .stage_id
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("percent.04")
    );
    assert_eq!(print_a.questions[0].layout, QuestionLayout::Blank);
    assert!(print_a.questions[0].prompt.ends_with(" = __%"));

    let key04 = services.get_answer_key(&ws04_id).await.expect("key04");
    assert_eq!(key04.items.len(), 20);
    let grade04_answers: Vec<GradeAnswerItem> = key04
        .items
        .iter()
        .map(|it| GradeAnswerItem {
            position: it.position,
            given_answer: it.expected_display.clone(),
        })
        .collect();
    let graded04 = services
        .grade_worksheet(
            &student.id,
            &ws04_id,
            &GradeSubmission::Answers {
                answers: grade04_answers,
            },
            180,
            TZ_SP,
        )
        .await
        .expect("grade ws04 answers");
    assert_eq!(graded04.evaluation.accuracy_percent, 100);
    assert_eq!(graded04.evaluation.outcome, Outcome::Advance);

    // 3. Gerar erros distribuídos nas 4 outras tags (percent_of, percent_rate, percent_change, percent_inverse)
    //    usando folhas corrigidas no modo marks e no modo answers
    for (stage_num, use_marks) in [(5_u8, true), (11, false), (12, true), (15, false)] {
        set_progress(&pool, &student.id, Track::Percent, stage_num).await;
        let ws = services
            .create_worksheets(&student.id, Track::Percent, None, 1)
            .await
            .expect("create ws");
        let ws_id = ws[0].worksheet_id.clone();
        let key = services.get_answer_key(&ws_id).await.expect("key");

        let submission = if use_marks {
            GradeSubmission::Marks {
                marks: key
                    .items
                    .iter()
                    .map(|it| GradeMarkItem {
                        position: it.position,
                        correct: it.position > 2,
                        not_done: false,
                    })
                    .collect(),
            }
        } else {
            GradeSubmission::Answers {
                answers: key
                    .items
                    .iter()
                    .map(|it| GradeAnswerItem {
                        position: it.position,
                        given_answer: if it.position <= 2 {
                            "999999".to_string()
                        } else {
                            it.expected_display.clone()
                        },
                    })
                    .collect(),
            }
        };
        let graded = services
            .grade_worksheet(&student.id, &ws_id, &submission, 200, TZ_SP)
            .await
            .expect("grade ws");
        assert_eq!(graded.evaluation.accuracy_percent, 90);
    }

    // 4. Painel dos Pais agrega as demais etiquetas da trilha percent (top_tags limita às 5 mais frequentes)
    let common_errors = services
        .get_common_errors(&token, &student.id, 30, TZ_SP)
        .await
        .expect("common errors");
    let tag_names: Vec<&str> = common_errors
        .top_tags
        .iter()
        .map(|entry| entry.tag.as_str())
        .collect();
    for expected_tag in [
        "percent_of",
        "percent_rate",
        "percent_change",
        "percent_inverse",
    ] {
        assert!(
            tag_names.contains(&expected_tag),
            "Etiqueta '{expected_tag}' deveria aparecer no Painel dos Pais (tags: {tag_names:?})"
        );
    }

    // 5. Backup export + stage + restore preserva tudo da trilha percent
    let backup_file = guard.path().join("percent-backup.db");
    let exported = services
        .export_backup_to(&backup_file)
        .await
        .expect("export backup");
    assert!(exported.size_bytes > 0);
    let info = services
        .inspect_backup_candidate(&backup_file)
        .await
        .expect("inspect backup");
    assert_eq!(info.students_count, 1);
    assert!(info.blocks_count >= 6);
    assert!(info.worksheets_count >= 5);

    pool.close().await;

    let restore_guard = TempDirGuard::new("restore_target");
    let target_db = restore_guard.path().join("degrau.db");
    let target_pool = init_db(&target_db).await.expect("init target db");
    target_pool.close().await;

    stage_pending_restore(&backup_file, &target_db)
        .await
        .expect("stage restore");
    let outcome = apply_pending_restore(&target_db)
        .await
        .expect("apply restore");
    assert!(matches!(outcome, degrau_core::RestoreOutcome::Applied));

    let restored_pool = init_db(&target_db).await.expect("reopen restored db");
    let restored_store =
        SqliteStore::with_db_path(restored_pool.clone(), target_db.clone()).into_bundle();
    let restored_services = CoreServices::with_seed_and_clock(
        restored_store,
        Arc::new(FixedSeedSource::stepping(601)),
        Arc::new(FixedClock::new(BASE_UNIX + 60)),
    );

    let restored_students = restored_services
        .list_students()
        .await
        .expect("list restored students");
    assert_eq!(restored_students.len(), 1);
    assert_eq!(restored_students[0].name, "Gabriel");

    let restored_ws = restored_services
        .list_worksheets(&restored_students[0].id, None)
        .await
        .expect("list restored worksheets");
    assert!(restored_ws.iter().any(|w| w.worksheet_id == ws04_id));
    let reprinted = restored_services
        .get_worksheet_for_print(&ws04_id)
        .await
        .expect("reprint restored ws04");
    assert_eq!(reprinted.questions, print_a.questions);

    restored_pool.close().await;
}
