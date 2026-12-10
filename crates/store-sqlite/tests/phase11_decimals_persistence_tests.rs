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
const BASE_UNIX: i64 = 1_765_050_000;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("degrau_p11_{prefix}_{}", Uuid::now_v7()));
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
        Arc::new(FixedSeedSource::stepping(401)),
        Arc::new(FixedClock::new(BASE_UNIX)),
    );
    (services, pool, db_path)
}

async fn set_progress(pool: &sqlx::SqlitePool, student_id: &str, track: Track, stage_num: u8) {
    let store = SqliteStore::new(pool.clone());
    let ts = "2026-12-06T12:00:00Z";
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
async fn decimals_prerequisites_all_four_guards_and_manual_unlock() {
    let guard = TempDirGuard::new("prereqs");
    let (services, pool, _) = setup_services(guard.path()).await;

    let catalog = services.list_track_catalog();
    assert_eq!(catalog.len(), 9);
    let dec_info = catalog
        .iter()
        .find(|t| t.track == Track::Decimals)
        .expect("decimals in catalog");
    assert_eq!(dec_info.stage_count, 16);
    assert_eq!(
        dec_info.prerequisites,
        vec![
            Prerequisite {
                track: Track::Addition,
                min_stage_index: 7,
            },
            Prerequisite {
                track: Track::Subtraction,
                min_stage_index: 7,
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
            name: "Lucas".to_string(),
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
        .find(|s| s.track == Track::Decimals)
        .expect("decimals");
    assert!(!st0.unlocked);
    assert_eq!(st0.reason, TrackUnlockReason::Locked);
    assert_eq!(st0.missing.len(), 4);

    assert!(services
        .start_block(&student.id, Track::Decimals, TZ_SP)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .start_placement(&student.id, Track::Decimals)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .create_worksheets(&student.id, Track::Decimals, None, 1)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .create_placement_worksheet(&student.id, Track::Decimals)
        .await
        .unwrap_err()
        .is_track_locked());

    // 2. Pré-requisitos parciais (falta division >= 3) continuam bloqueando
    set_progress(&pool, &student.id, Track::Addition, 7).await;
    set_progress(&pool, &student.id, Track::Subtraction, 7).await;
    set_progress(&pool, &student.id, Track::Multiplication, 6).await;
    set_progress(&pool, &student.id, Track::Division, 2).await;

    let st_partial = services
        .get_track_status(&student.id)
        .await
        .expect("partial status")
        .into_iter()
        .find(|s| s.track == Track::Decimals)
        .expect("decimals");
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
        .set_track_unlocked(&token, &student.id, Track::Decimals, true)
        .await
        .expect("manual unlock");
    assert!(manual.unlocked);
    assert_eq!(manual.reason, TrackUnlockReason::ParentUnlocked);

    let started = services
        .start_block(&student.id, Track::Decimals, TZ_SP)
        .await
        .expect("start decimals.01");
    assert_eq!(started.stage_id.to_string(), "decimals.01");
    assert_eq!(started.questions[0].layout, QuestionLayout::Blank);
    assert_eq!(started.questions[0].answer_kind, AnswerKind::Integer);

    // 4. Revogar liberação manual e cumprir division.03 libera por PrerequisiteMet
    services
        .set_track_unlocked(&token, &student.id, Track::Decimals, false)
        .await
        .expect("relock");
    set_progress(&pool, &student.id, Track::Division, 3).await;

    let st_met = services
        .get_track_status(&student.id)
        .await
        .expect("met status")
        .into_iter()
        .find(|s| s.track == Track::Decimals)
        .expect("decimals");
    assert!(st_met.unlocked);
    assert_eq!(st_met.reason, TrackUnlockReason::PrerequisiteMet);
    assert!(st_met.missing.is_empty());

    pool.close().await;
}

#[tokio::test]
async fn decimals_screen_paper_answers_and_marks_panel_tags_and_backup_roundtrip() {
    let guard = TempDirGuard::new("full_flow");
    let (services, pool, _) = setup_services(guard.path()).await;

    let student = services
        .create_student(&CreateStudentInput {
            name: "Sofia".to_string(),
            birth_year: Some(2014),
        })
        .await
        .expect("create student");

    services
        .setup_parent_pin("1357", "1357")
        .await
        .expect("setup pin");
    let token = services
        .unlock_parent_panel("1357")
        .await
        .expect("unlock")
        .token;
    services
        .set_track_unlocked(&token, &student.id, Track::Decimals, true)
        .await
        .expect("unlock decimals");

    // 1. Bloco na tela em decimals.03 (fração decimal -> decimal, AnswerKind::Decimal)
    set_progress(&pool, &student.id, Track::Decimals, 3).await;
    let blk3 = services
        .start_block(&student.id, Track::Decimals, TZ_SP)
        .await
        .expect("start decimals.03");
    assert_eq!(blk3.stage_id.to_string(), "decimals.03");
    assert!(blk3.answer_formats.contains(&AnswerKind::Decimal));

    // Resolve 19 corretamente (alternando vírgula, ponto e zero à direita) e 1 errada com fração "1/2"
    let answers3: Vec<SubmittedAnswerInput> = blk3
        .questions
        .iter()
        .enumerate()
        .map(|(idx, q)| {
            let given = if q.position == 1 {
                "1/2".to_string() // Fração recusada como resposta decimal => Wrong (nunca NotSimplified)
            } else {
                let (ns, ds) = q.prompt.split_once('/').expect("n/d");
                let n: i64 = ns.parse().expect("n");
                let d: i64 = ds.parse().expect("d");
                let scale = match d {
                    10 => 1,
                    100 => 2,
                    _ => 3,
                };
                let canon = degrau_core::canonical_decimal(n, scale)
                    .expect("canon")
                    .to_string();
                match idx % 3 {
                    0 => canon,
                    1 => canon.replace(',', "."),
                    _ => format!("{canon}0"),
                }
            };
            SubmittedAnswerInput {
                position: q.position,
                given_answer: given,
                elapsed_ms: 4000,
            }
        })
        .collect();

    let sub3 = services
        .submit_block(&blk3.block_id, &answers3)
        .await
        .expect("submit decimals.03");
    assert_eq!(sub3.evaluation.accuracy_percent, 95);
    assert_eq!(sub3.review.len(), 1);
    assert_eq!(sub3.review[0].reason, Some(IncorrectReason::Wrong));

    // 2. Folha A4 com kind decimal (decimals.03) -> reimpressão idêntica + correção Answers
    let created_ws_ans = services
        .create_worksheets(
            &student.id,
            Track::Decimals,
            Some(StageId::new(Track::Decimals, 3).expect("decimals.03")),
            1,
        )
        .await
        .expect("create ws3");
    let ws_ans_id = &created_ws_ans[0].worksheet_id;

    let print1 = services
        .get_worksheet_for_print(ws_ans_id)
        .await
        .expect("print1");
    let print2 = services
        .get_worksheet_for_print(ws_ans_id)
        .await
        .expect("print2");
    assert_eq!(print1.questions, print2.questions);
    assert!(print1
        .questions
        .iter()
        .all(|q| q.answer_kind == AnswerKind::Decimal));

    let ak = services.get_answer_key(ws_ans_id).await.expect("ak");
    assert!(ak.items.iter().all(|it| it.expected_display.contains(',')));

    // Corrige usando ponto e zeros à direita em metade, vírgula na outra, e 1 erro em decimal_fraction
    let grade_answers: Vec<GradeAnswerItem> = ak
        .items
        .iter()
        .enumerate()
        .map(|(i, it)| GradeAnswerItem {
            position: it.position,
            given_answer: if it.position == 2 {
                "9,999".to_string()
            } else if i % 2 == 0 {
                it.expected_display.replace(',', ".")
            } else {
                format!("{}0", it.expected_display)
            },
        })
        .collect();
    let graded_ans = services
        .grade_worksheet(
            &student.id,
            ws_ans_id,
            &GradeSubmission::Answers {
                answers: grade_answers,
            },
            140,
            TZ_SP,
        )
        .await
        .expect("grade ws answers");
    assert_eq!(graded_ans.evaluation.accuracy_percent, 95);
    assert_eq!(graded_ans.review.len(), 1);
    assert_eq!(graded_ans.review[0].reason, Some(IncorrectReason::Wrong));

    // 3. Folha A4 em decimals.12 corrigida em modo Marks com 1 erro (gera tag decimal_mul no painel)
    let created_ws_marks = services
        .create_worksheets(
            &student.id,
            Track::Decimals,
            Some(StageId::new(Track::Decimals, 12).expect("decimals.12")),
            1,
        )
        .await
        .expect("create ws12");
    let ws_marks_id = &created_ws_marks[0].worksheet_id;
    let marks: Vec<GradeMarkItem> = (1..=20_u32)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: pos != 1,
            not_done: false,
        })
        .collect();
    let graded_marks = services
        .grade_worksheet(
            &student.id,
            ws_marks_id,
            &GradeSubmission::Marks { marks },
            160,
            TZ_SP,
        )
        .await
        .expect("grade ws marks");
    assert_eq!(graded_marks.evaluation.accuracy_percent, 95);
    assert_eq!(graded_marks.evaluation.outcome, Outcome::Advance);

    // Painel dos Pais exibe tags decimal_fraction e decimal_mul
    let common = services
        .get_common_errors(&token, &student.id, 30, TZ_SP)
        .await
        .expect("common errors");
    assert!(common
        .top_tags
        .iter()
        .any(|t| t.tag == "decimal_fraction" && t.count >= 2));
    assert!(common
        .top_tags
        .iter()
        .any(|t| t.tag == "decimal_mul" && t.count >= 1));

    // 4. Backup e restore roundtrip preservando a trilha decimals
    services
        .mark_stage_intro_seen(
            &student.id,
            &StageId::new(Track::Decimals, 3).expect("decimals.03"),
        )
        .await
        .expect("intro seen");

    let backup_path = guard.path().join("decimals-backup.db");
    degrau_store_sqlite::export_sqlite_backup(&pool, &backup_path)
        .await
        .expect("export backup");
    pool.close().await;

    let restore_dir = TempDirGuard::new("restore");
    let restored_db = restore_dir.path().join("degrau.db");
    let p_init = init_db(&restored_db).await.expect("init restored");
    p_init.close().await;

    stage_pending_restore(&backup_path, &restored_db)
        .await
        .expect("stage restore");
    apply_pending_restore(&restored_db)
        .await
        .expect("apply restore");

    let (restored_services, restored_pool, _) = setup_services(restore_dir.path()).await;
    let restored_token = restored_services
        .unlock_parent_panel("1357")
        .await
        .expect("unlock restored")
        .token;

    let restored_ov = restored_services
        .get_student_overview(&restored_token, &student.id, 30, TZ_SP)
        .await
        .expect("restored overview");
    let dec_ov = restored_ov
        .tracks
        .iter()
        .find(|t| t.track == Track::Decimals)
        .expect("decimals overview");
    assert_eq!(dec_ov.blocks_in_range, 3);

    let restored_ws = restored_services
        .get_worksheet_for_print(ws_ans_id)
        .await
        .expect("reprint restored ws");
    assert_eq!(restored_ws.track, Track::Decimals);
    assert_eq!(restored_ws.questions, print1.questions);

    restored_pool.close().await;
}
