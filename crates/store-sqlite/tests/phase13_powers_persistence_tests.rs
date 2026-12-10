use degrau_core::{
    AnswerKind, CoreServices, CreateStudentInput, FixedClock, FixedSeedSource, GradeAnswerItem,
    GradeMarkItem, GradeSubmission, Outcome, Prerequisite, ProgressStore, QuestionLayout, StageId,
    StudentProgressRecord, Track, TrackUnlockReason,
};
use degrau_store_sqlite::{apply_pending_restore, init_db, stage_pending_restore, SqliteStore};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

const TZ_SP: i32 = -180;
const BASE_UNIX: i64 = 1_765_200_000;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("degrau_p13_{prefix}_{}", Uuid::now_v7()));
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
        Arc::new(FixedSeedSource::stepping(701)),
        Arc::new(FixedClock::new(BASE_UNIX)),
    );
    (services, pool, db_path)
}

async fn set_progress(pool: &sqlx::SqlitePool, student_id: &str, track: Track, stage_num: u8) {
    let store = SqliteStore::new(pool.clone());
    let ts = "2026-12-07T07:00:00Z";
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
async fn powers_prerequisites_all_four_guards_and_manual_unlock() {
    let guard = TempDirGuard::new("prereqs");
    let (services, pool, _) = setup_services(guard.path()).await;

    let catalog = services.list_track_catalog();
    assert_eq!(catalog.len(), 9);
    let pw_info = catalog
        .iter()
        .find(|t| t.track == Track::Powers)
        .expect("powers in catalog");
    assert_eq!(pw_info.stage_count, 12);
    assert_eq!(
        pw_info.prerequisites,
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

    let student = services
        .create_student(&CreateStudentInput {
            name: "Mateus".to_string(),
            birth_year: Some(2014),
        })
        .await
        .expect("create student");

    // 1. Inicialmente bloqueada em todos os 4 pontos de entrada
    let st0 = services
        .get_track_status(&student.id)
        .await
        .expect("status")
        .into_iter()
        .find(|s| s.track == Track::Powers)
        .expect("powers");
    assert!(!st0.unlocked);
    assert_eq!(st0.reason, TrackUnlockReason::Locked);
    assert_eq!(st0.missing.len(), 2);

    assert!(services
        .start_block(&student.id, Track::Powers, TZ_SP)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .start_placement(&student.id, Track::Powers)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .create_worksheets(&student.id, Track::Powers, None, 1)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .create_placement_worksheet(&student.id, Track::Powers)
        .await
        .unwrap_err()
        .is_track_locked());

    // 2. Pré-requisito parcial (falta division >= 3) continua bloqueando
    set_progress(&pool, &student.id, Track::Multiplication, 6).await;
    set_progress(&pool, &student.id, Track::Division, 2).await;

    let st_partial = services
        .get_track_status(&student.id)
        .await
        .expect("partial")
        .into_iter()
        .find(|s| s.track == Track::Powers)
        .expect("powers");
    assert!(!st_partial.unlocked);
    assert_eq!(st_partial.missing.len(), 1);
    assert_eq!(st_partial.missing[0].track, Track::Division);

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
        .set_track_unlocked(&token, &student.id, Track::Powers, true)
        .await
        .expect("manual unlock");
    assert!(manual.unlocked);
    assert_eq!(manual.reason, TrackUnlockReason::ParentUnlocked);

    let started = services
        .start_block(&student.id, Track::Powers, TZ_SP)
        .await
        .expect("start powers.01");
    assert_eq!(started.stage_id.to_string(), "powers.01");
    assert_eq!(started.questions[0].layout, QuestionLayout::Equation);
    assert_eq!(started.questions[0].answer_kind, AnswerKind::Integer);

    // 4. Revogar liberação manual e cumprir division.03 libera por PrerequisiteMet
    services
        .set_track_unlocked(&token, &student.id, Track::Powers, false)
        .await
        .expect("relock");
    set_progress(&pool, &student.id, Track::Division, 3).await;

    let st_met = services
        .get_track_status(&student.id)
        .await
        .expect("met")
        .into_iter()
        .find(|s| s.track == Track::Powers)
        .expect("powers");
    assert!(st_met.unlocked);
    assert_eq!(st_met.reason, TrackUnlockReason::PrerequisiteMet);
    assert!(st_met.missing.is_empty());

    pool.close().await;
}

#[tokio::test]
async fn powers_worksheets_answers_and_marks_panel_tags_and_backup_roundtrip() {
    let guard = TempDirGuard::new("full_flow");
    let (services, pool, _) = setup_services(guard.path()).await;

    let student = services
        .create_student(&CreateStudentInput {
            name: "Clara".to_string(),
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
        .set_track_unlocked(&token, &student.id, Track::Powers, true)
        .await
        .expect("unlock powers");

    // 1. Folha em powers.10 (tags: power, order_ops): reimpressão idêntica + correção modo answers
    set_progress(&pool, &student.id, Track::Powers, 10).await;
    let ws10_list = services
        .create_worksheets(&student.id, Track::Powers, None, 1)
        .await
        .expect("create ws10");
    let ws10_id = ws10_list[0].worksheet_id.clone();

    let print_a = services
        .get_worksheet_for_print(&ws10_id)
        .await
        .expect("print a");
    let print_b = services
        .get_worksheet_for_print(&ws10_id)
        .await
        .expect("print b");
    assert_eq!(print_a.questions, print_b.questions);
    assert_eq!(
        print_a
            .stage_id
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("powers.10")
    );

    let key10 = services.get_answer_key(&ws10_id).await.expect("key10");
    let grade10_answers: Vec<GradeAnswerItem> = key10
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
        .collect();
    let graded10 = services
        .grade_worksheet(
            &student.id,
            &ws10_id,
            &GradeSubmission::Answers {
                answers: grade10_answers,
            },
            200,
            TZ_SP,
        )
        .await
        .expect("grade ws10");
    assert_eq!(graded10.evaluation.accuracy_percent, 90);
    assert_eq!(graded10.evaluation.outcome, Outcome::Advance);

    // 2. Folha em powers.12 (tags: root, pythagoras): correção modo marks
    set_progress(&pool, &student.id, Track::Powers, 12).await;
    let ws12_list = services
        .create_worksheets(&student.id, Track::Powers, None, 1)
        .await
        .expect("create ws12");
    let ws12_id = ws12_list[0].worksheet_id.clone();
    let key12 = services.get_answer_key(&ws12_id).await.expect("key12");
    let grade12_marks: Vec<GradeMarkItem> = key12
        .items
        .iter()
        .map(|it| GradeMarkItem {
            position: it.position,
            correct: it.position > 2,
            not_done: false,
        })
        .collect();
    let graded12 = services
        .grade_worksheet(
            &student.id,
            &ws12_id,
            &GradeSubmission::Marks {
                marks: grade12_marks,
            },
            220,
            TZ_SP,
        )
        .await
        .expect("grade ws12");
    assert_eq!(graded12.evaluation.accuracy_percent, 90);

    // 3. Painel dos Pais agrega todas as 4 etiquetas: power, root, order_ops, pythagoras
    let common_errors = services
        .get_common_errors(&token, &student.id, 30, TZ_SP)
        .await
        .expect("common errors");
    let tag_names: Vec<&str> = common_errors
        .top_tags
        .iter()
        .map(|entry| entry.tag.as_str())
        .collect();
    for expected_tag in ["power", "root", "order_ops", "pythagoras"] {
        assert!(
            tag_names.contains(&expected_tag),
            "Etiqueta '{expected_tag}' deveria aparecer no Painel dos Pais (tags: {tag_names:?})"
        );
    }

    // 4. Backup export + stage + restore preserva folhas e progresso de powers
    let backup_file = guard.path().join("powers-backup.db");
    let exported = services
        .export_backup_to(&backup_file)
        .await
        .expect("export backup");
    assert!(exported.size_bytes > 0);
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
        Arc::new(FixedSeedSource::stepping(801)),
        Arc::new(FixedClock::new(BASE_UNIX + 60)),
    );

    let restored_students = restored_services
        .list_students()
        .await
        .expect("list restored students");
    assert_eq!(restored_students.len(), 1);
    assert_eq!(restored_students[0].name, "Clara");

    let reprinted = restored_services
        .get_worksheet_for_print(&ws10_id)
        .await
        .expect("reprint restored ws10");
    assert_eq!(reprinted.questions, print_a.questions);

    restored_pool.close().await;
}
