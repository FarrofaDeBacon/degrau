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
const BASE_UNIX: i64 = 1_764_950_000;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("degrau_p10_{prefix}_{}", Uuid::now_v7()));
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
        Arc::new(FixedSeedSource::stepping(301)),
        Arc::new(FixedClock::new(BASE_UNIX)),
    );
    (services, pool, db_path)
}

async fn set_progress(pool: &sqlx::SqlitePool, student_id: &str, track: Track, stage_num: u8) {
    let store = SqliteStore::new(pool.clone());
    let ts = "2026-12-06T10:00:00Z";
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
async fn fractions_prerequisites_all_four_guards_and_manual_unlock() {
    let guard = TempDirGuard::new("prereqs");
    let (services, pool, _) = setup_services(guard.path()).await;

    let catalog = services.list_track_catalog();
    let frac_info = catalog
        .iter()
        .find(|t| t.track == Track::Fractions)
        .expect("fractions in catalog");
    assert_eq!(frac_info.stage_count, 16);
    assert_eq!(
        frac_info.prerequisites,
        vec![
            Prerequisite {
                track: Track::Factors,
                min_stage_index: 6,
            },
            Prerequisite {
                track: Track::Multiplication,
                min_stage_index: 5,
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
        .find(|s| s.track == Track::Fractions)
        .expect("fractions");
    assert!(!st0.unlocked);
    assert_eq!(st0.reason, TrackUnlockReason::Locked);
    assert_eq!(st0.missing.len(), 3);

    assert!(services
        .start_block(&student.id, Track::Fractions, TZ_SP)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .start_placement(&student.id, Track::Fractions)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .create_worksheets(&student.id, Track::Fractions, None, 1)
        .await
        .unwrap_err()
        .is_track_locked());
    assert!(services
        .create_placement_worksheet(&student.id, Track::Fractions)
        .await
        .unwrap_err()
        .is_track_locked());

    // 2. Pré-requisitos parciais (falta division >= 3) continuam bloqueando
    set_progress(&pool, &student.id, Track::Factors, 6).await;
    set_progress(&pool, &student.id, Track::Multiplication, 5).await;
    set_progress(&pool, &student.id, Track::Division, 2).await;

    let st_partial = services
        .get_track_status(&student.id)
        .await
        .expect("partial status")
        .into_iter()
        .find(|s| s.track == Track::Fractions)
        .expect("fractions");
    assert!(!st_partial.unlocked);
    assert_eq!(st_partial.missing.len(), 1);
    assert_eq!(st_partial.missing[0].track, Track::Division);

    // 3. Liberação manual pelo Painel dos Pais destrava imediatamente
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
        .set_track_unlocked(&token, &student.id, Track::Fractions, true)
        .await
        .expect("manual unlock");
    assert!(manual.unlocked);
    assert_eq!(manual.reason, TrackUnlockReason::ParentUnlocked);

    // Consegue iniciar bloco e nivelamento em Frações
    let started = services
        .start_block(&student.id, Track::Fractions, TZ_SP)
        .await
        .expect("start fractions.01");
    assert_eq!(started.stage_id.to_string(), "fractions.01");
    assert_eq!(started.questions[0].layout, QuestionLayout::Blank);
    assert_eq!(started.questions[0].answer_kind, AnswerKind::Integer);

    // 4. Revogar liberação manual e cumprir division.03 libera por pré-requisito
    services
        .set_track_unlocked(&token, &student.id, Track::Fractions, false)
        .await
        .expect("relock");
    set_progress(&pool, &student.id, Track::Division, 3).await;

    let st_met = services
        .get_track_status(&student.id)
        .await
        .expect("met status")
        .into_iter()
        .find(|s| s.track == Track::Fractions)
        .expect("fractions");
    assert!(st_met.unlocked);
    assert_eq!(st_met.reason, TrackUnlockReason::PrerequisiteMet);
    assert!(st_met.missing.is_empty());

    pool.close().await;
}

#[tokio::test]
async fn fractions_screen_not_simplified_wrong_format_panel_tag_paper_and_backup_roundtrip() {
    let guard = TempDirGuard::new("full_flow");
    let (services, pool, _db_path) = setup_services(guard.path()).await;

    let student = services
        .create_student(&CreateStudentInput {
            name: "Bia".to_string(),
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
        .set_track_unlocked(&token, &student.id, Track::Fractions, true)
        .await
        .expect("unlock fractions");

    // 1. Bloco na tela em fractions.03 (Simplificar frações -> AnswerKind::Fraction)
    // Força progresso direto em fractions.03 para testar NotSimplified
    set_progress(&pool, &student.id, Track::Fractions, 3).await;
    let blk3 = services
        .start_block(&student.id, Track::Fractions, TZ_SP)
        .await
        .expect("start fractions.03");
    assert_eq!(blk3.stage_id.to_string(), "fractions.03");
    assert!(blk3.answer_formats.contains(&AnswerKind::Fraction));

    // Na questão 1, devolve exatamente o próprio prompt (ex.: "4/6"), que tem o mesmo valor mas NÃO está simplificado!
    // Na questão 2, devolve resposta errada ("99/100").
    // Nas demais 18, resolve simplificando.
    let answers3: Vec<SubmittedAnswerInput> = blk3
        .questions
        .iter()
        .map(|q| {
            let given = if q.position == 1 {
                q.prompt.clone() // mesmo valor, não simplificado!
            } else if q.position == 2 {
                "99/100".to_string()
            } else {
                // Simplifica a fração do prompt "n/d"
                let (n_s, d_s) = q.prompt.split_once('/').expect("n/d");
                let n: i64 = n_s.parse().expect("n");
                let d: i64 = d_s.parse().expect("d");
                degrau_core::engine::canonical(n, d)
                    .expect("canonical")
                    .to_string()
            };
            SubmittedAnswerInput {
                position: q.position,
                given_answer: given,
                elapsed_ms: 4000,
            }
        })
        .collect();

    let submitted3 = services
        .submit_block(&blk3.block_id, &answers3)
        .await
        .expect("submit fractions.03");
    assert_eq!(submitted3.evaluation.accuracy_percent, 90);
    assert_eq!(submitted3.review.len(), 2);

    let r1 = submitted3
        .review
        .iter()
        .find(|r| r.position == 1)
        .expect("review pos 1");
    assert_eq!(r1.reason, Some(IncorrectReason::NotSimplified));

    let r2 = submitted3
        .review
        .iter()
        .find(|r| r.position == 2)
        .expect("review pos 2");
    assert_eq!(r2.reason, Some(IncorrectReason::Wrong));

    // Painel dos pais agrega a tag "not_simplified" (e "simplify") em get_common_errors!
    let common = services
        .get_common_errors(&token, &student.id, 30, TZ_SP)
        .await
        .expect("common errors");
    assert!(
        common
            .top_tags
            .iter()
            .any(|t| t.tag == "not_simplified" && t.count >= 1),
        "Tag not_simplified deve aparecer no Painel dos Pais: {:?}",
        common.top_tags
    );
    assert!(
        common.top_tags.iter().any(|t| t.tag == "simplify"),
        "Tag simplify deve aparecer no Painel dos Pais: {:?}",
        common.top_tags
    );

    // 2. Bloco na tela em fractions.08 (Imprópria -> Misto): devolver a própria imprópria => WrongFormat
    set_progress(&pool, &student.id, Track::Fractions, 8).await;
    let blk8 = services
        .start_block(&student.id, Track::Fractions, TZ_SP)
        .await
        .expect("start fractions.08");
    assert!(blk8.answer_formats.contains(&AnswerKind::Mixed));

    let answers8: Vec<SubmittedAnswerInput> = blk8
        .questions
        .iter()
        .map(|q| {
            let (n_s, d_s) = q.prompt.split_once('/').expect("n/d");
            let n: i64 = n_s.parse().expect("n");
            let d: i64 = d_s.parse().expect("d");
            let given = if q.position == 1 {
                q.prompt.clone() // imprópria irredutível (ex.: "7/4") => WrongFormat!
            } else {
                degrau_core::engine::canonical(n, d)
                    .expect("canonical")
                    .to_string()
            };
            SubmittedAnswerInput {
                position: q.position,
                given_answer: given,
                elapsed_ms: 5000,
            }
        })
        .collect();

    let submitted8 = services
        .submit_block(&blk8.block_id, &answers8)
        .await
        .expect("submit fractions.08");
    assert_eq!(submitted8.review.len(), 1);
    assert_eq!(
        submitted8.review[0].reason,
        Some(IncorrectReason::WrongFormat)
    );

    // 3. Folha A4 em fractions.03 (modo Answers com NotSimplified) e fractions.08 (modo Marks)
    let created_ws3 = services
        .create_worksheets(
            &student.id,
            Track::Fractions,
            Some(StageId::new(Track::Fractions, 3).expect("fractions.03")),
            1,
        )
        .await
        .expect("create ws fractions.03");
    let ws3_id = &created_ws3[0].worksheet_id;
    let printable3 = services
        .get_worksheet_for_print(ws3_id)
        .await
        .expect("print ws3");
    assert_eq!(printable3.questions.len(), 20);
    assert!(printable3
        .questions
        .iter()
        .all(|q| q.answer_kind == AnswerKind::Fraction));
    let ak3 = services.get_answer_key(ws3_id).await.expect("ak3");
    assert_eq!(ak3.items.len(), 20);

    let ws3_answers: Vec<GradeAnswerItem> = printable3
        .questions
        .iter()
        .enumerate()
        .map(|(idx, q)| GradeAnswerItem {
            position: q.position,
            given_answer: if q.position == 1 {
                q.prompt.clone() // NotSimplified na folha de papel!
            } else {
                ak3.items[idx].expected_display.clone()
            },
        })
        .collect();
    let graded3 = services
        .grade_worksheet(
            &student.id,
            ws3_id,
            &GradeSubmission::Answers {
                answers: ws3_answers,
            },
            120,
            TZ_SP,
        )
        .await
        .expect("grade ws3");
    assert_eq!(graded3.review.len(), 1);
    assert_eq!(
        graded3.review[0].reason,
        Some(IncorrectReason::NotSimplified)
    );

    // Folha em fractions.08 corrigida por Marks
    let created_ws8 = services
        .create_worksheets(
            &student.id,
            Track::Fractions,
            Some(StageId::new(Track::Fractions, 8).expect("fractions.08")),
            1,
        )
        .await
        .expect("create ws fractions.08");
    let ws8_id = &created_ws8[0].worksheet_id;
    let marks8: Vec<GradeMarkItem> = (1..=20_u32)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: true,
            not_done: false,
        })
        .collect();
    let graded8 = services
        .grade_worksheet(
            &student.id,
            ws8_id,
            &GradeSubmission::Marks { marks: marks8 },
            150,
            TZ_SP,
        )
        .await
        .expect("grade ws8 marks");
    assert_eq!(graded8.evaluation.outcome, Outcome::Advance);

    // 4. Backup e restore roundtrip preservando todo o histórico de Frações
    services
        .mark_stage_intro_seen(
            &student.id,
            &StageId::new(Track::Fractions, 3).expect("fractions.03"),
        )
        .await
        .expect("intro seen");

    let backup_path = guard.path().join("fractions-backup.db");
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
    let frac_ov = restored_ov
        .tracks
        .iter()
        .find(|t| t.track == Track::Fractions)
        .expect("fractions overview");
    assert_eq!(frac_ov.blocks_in_range, 4);

    let restored_errors = restored_services
        .get_common_errors(&restored_token, &student.id, 30, TZ_SP)
        .await
        .expect("restored errors");
    assert!(restored_errors
        .top_tags
        .iter()
        .any(|t| t.tag == "not_simplified" && t.count >= 2));

    let restored_ws = restored_services
        .get_worksheet_for_print(ws3_id)
        .await
        .expect("reprint restored ws3");
    assert_eq!(restored_ws.track, Track::Fractions);
    assert_eq!(restored_ws.questions.len(), 20);

    restored_pool.close().await;
}
