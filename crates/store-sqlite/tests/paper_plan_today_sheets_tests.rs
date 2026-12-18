use degrau_core::{
    allocate_auto_paper_sheets, count_allocated_sheets, levels, AutoTrackAllocationInput,
    CoreError, CoreServices, CreateStudentInput, FixedClock, FixedSeedSource, GradeMarkItem,
    GradeSubmission, PaperPlanSource, RestoreOutcome, StageId, Track, WorksheetStatus,
};
use degrau_store_sqlite::{apply_pending_restore, close_db_pool, init_db, SqliteStore};
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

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

async fn setup_services_at(
    unix_ts: i64,
    seed: u64,
) -> (
    TempDirGuard,
    PathBuf,
    degrau_store_sqlite::DbPool,
    CoreServices,
    Arc<FixedClock>,
) {
    let dir = TempDirGuard::new("paper_plan");
    let db_path = dir.path.join("degrau.db");
    let pool = init_db(&db_path).await.expect("init_db");
    let bundle = SqliteStore::with_db_path(pool.clone(), db_path.clone()).into_bundle();
    let clock = Arc::new(FixedClock::new(unix_ts));
    let seeds = Arc::new(FixedSeedSource::stepping(seed));
    let services = CoreServices::with_seed_and_clock(bundle, seeds, clock.clone());
    (dir, db_path, pool, services, clock)
}

async fn seed_progress_via_block(
    services: &CoreServices,
    student_id: &str,
    track: Track,
    tz_offset: i32,
) {
    let ws_list = services
        .create_worksheets(student_id, track, None, 1)
        .await
        .expect("create ws");
    let ws_id = &ws_list[0].worksheet_id;
    let marks: Vec<GradeMarkItem> = (1..=20)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: true,
            not_done: false,
        })
        .collect();
    services
        .grade_worksheet(
            student_id,
            ws_id,
            &GradeSubmission::Marks { marks },
            120,
            tz_offset,
        )
        .await
        .expect("grade ws");
}

#[test]
fn allocate_auto_paper_sheets_exhaustive_table_and_no_consecutive_repeats() {
    let all_tracks = [
        Track::Addition,
        Track::Subtraction,
        Track::Multiplication,
        Track::Division,
        Track::Factors,
    ];

    // Sem elegíveis => vazio
    assert!(allocate_auto_paper_sheets(4, None, &[]).is_empty());

    // 1..=6 blocos x 1..=5 trilhas elegíveis
    for blocks in 1..=6u32 {
        for num_tracks in 1..=5usize {
            let candidates: Vec<AutoTrackAllocationInput> = (0..num_tracks)
                .map(|idx| AutoTrackAllocationInput {
                    track: all_tracks[idx],
                    stage_index: (idx as u8) + 1,
                    last_practice: None,
                })
                .collect();

            for &last_today in &[None, Some(all_tracks[0])] {
                let seq = allocate_auto_paper_sheets(blocks, last_today, &candidates);
                assert_eq!(
                    seq.len() as u32,
                    blocks,
                    "blocks={blocks}, tracks={num_tracks}, last={last_today:?}"
                );

                if num_tracks >= 2 {
                    if let Some(prev) = last_today {
                        assert_ne!(
                            seq[0], prev,
                            "primeira escolha não deve repetir last_track_today"
                        );
                    }
                    for pair in seq.windows(2) {
                        assert_ne!(
                            pair[0], pair[1],
                            "nenhuma trilha pode repetir em duas escolhas seguidas: {seq:?}"
                        );
                    }
                } else {
                    assert!(seq.iter().all(|&t| t == all_tracks[0]));
                }

                let counts = count_allocated_sheets(&seq);
                let total: u32 = counts.values().sum();
                assert_eq!(total, blocks);
            }
        }
    }

    // Prioridade para menor stage_index (Addition etapa 1 vs Subtraction etapa 4, 3 blocos)
    let cands = vec![
        AutoTrackAllocationInput {
            track: Track::Addition,
            stage_index: 1,
            last_practice: Some((100, "b1".into())),
        },
        AutoTrackAllocationInput {
            track: Track::Subtraction,
            stage_index: 4,
            last_practice: Some((50, "b2".into())),
        },
    ];
    let seq = allocate_auto_paper_sheets(3, None, &cands);
    assert_eq!(
        seq,
        vec![Track::Addition, Track::Subtraction, Track::Addition]
    );
}

#[tokio::test]
async fn paper_plan_auto_allocation_completed_tracks_pace_and_no_eligible() {
    let day0: i64 = 1_797_600_000; // 2026-12-18 13:20 UTC
                                   // Inicia 2 dias antes para semear histórico sem retroceder o relógio
    let (_dir, _db_path, pool, services, clock) = setup_services_at(day0 - 172_800, 101).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "PlanoAluno".into(),
            birth_year: Some(2016),
        })
        .await
        .expect("student");

    // 1. Sem trilhas com progresso => has_eligible_tracks = false, todas com 0 folhas
    let plan0 = services
        .get_paper_plan(&student.id, -180)
        .await
        .expect("plan0");
    assert!(!plan0.has_eligible_tracks);
    assert_eq!(plan0.daily_block_count, 3);
    assert_eq!(plan0.completed_blocks_today, 0);
    assert!(plan0.tracks.iter().all(|t| t.suggested_sheets == 0));

    // 2. Conclui Division (posiciona na etapa 4 via nivelamento perfeito, avança para etapa 5 e avança na etapa 5)
    let div_place = services
        .create_placement_worksheet(&student.id, Track::Division)
        .await
        .expect("div place");
    let place_marks: Vec<GradeMarkItem> = (1..=div_place.question_count)
        .map(|pos| GradeMarkItem {
            position: pos,
            correct: true,
            not_done: false,
        })
        .collect();
    services
        .grade_placement_worksheet(
            &student.id,
            &div_place.worksheet_id,
            &GradeSubmission::Marks { marks: place_marks },
        )
        .await
        .expect("grade div placement");
    // Etapa 4 -> avança para etapa 5
    seed_progress_via_block(&services, &student.id, Track::Division, -180).await;
    clock.advance_seconds(60);
    // Etapa 5 (última) -> Advance conclui a trilha
    seed_progress_via_block(&services, &student.id, Track::Division, -180).await;
    assert_eq!(
        services
            .get_progress(&student.id)
            .await
            .expect("prog")
            .tracks
            .iter()
            .find(|t| t.track == Track::Division)
            .unwrap()
            .current_stage,
        levels::last_stage(Track::Division)
    );

    // 3. Avança para "ontem" e cria progresso em Addition (etapa 2) e Subtraction (etapa 2)
    clock.advance_seconds(86_400);
    seed_progress_via_block(&services, &student.id, Track::Addition, -180).await;
    clock.advance_seconds(60);
    seed_progress_via_block(&services, &student.id, Track::Subtraction, -180).await;

    // 4. Avança para "hoje" (0 blocos feitos hoje, daily_block_count = 3)
    clock.advance_seconds(86_400 - 60);
    let plan1 = services
        .get_paper_plan(&student.id, -180)
        .await
        .expect("plan1");
    assert!(plan1.has_eligible_tracks);
    assert_eq!(plan1.completed_blocks_today, 0);
    let add1 = plan1
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .unwrap();
    let sub1 = plan1
        .tracks
        .iter()
        .find(|t| t.track == Track::Subtraction)
        .unwrap();
    let div_plan = plan1
        .tracks
        .iter()
        .find(|t| t.track == Track::Division)
        .unwrap();
    assert!(div_plan.track_completed);
    assert_eq!(div_plan.suggested_sheets, 0);
    // Addition foi praticada mais cedo => 2 folhas Addition, 1 folha Subtraction
    assert_eq!(add1.suggested_sheets, 2);
    assert_eq!(sub1.suggested_sheets, 1);
    assert_eq!(add1.source, PaperPlanSource::Auto);

    // 5. Blocos feitos hoje reduzem o total restante (1 feito hoje => restam 2)
    seed_progress_via_block(&services, &student.id, Track::Addition, -180).await;
    let plan2 = services
        .get_paper_plan(&student.id, -180)
        .await
        .expect("plan2");
    assert_eq!(plan2.completed_blocks_today, 1);
    let total_auto: u32 = plan2.tracks.iter().map(|t| t.suggested_sheets).sum();
    assert_eq!(total_auto, 2);

    // 6. Ritmo altera estimated_minutes_per_sheet
    let pin = services
        .setup_parent_pin("1234", "1234")
        .await
        .expect("pin");
    assert!(!pin.recovery_code.is_empty());
    let unlock = services.unlock_parent_panel("1234").await.expect("unlock");
    let base_min = plan2
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .unwrap()
        .estimated_minutes_per_sheet;
    services
        .set_student_pace(&unlock.token, &student.id, 200)
        .await
        .expect("pace 200");
    let plan_pace = services
        .get_paper_plan(&student.id, -180)
        .await
        .expect("plan_pace");
    let pace_min = plan_pace
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .unwrap()
        .estimated_minutes_per_sheet;
    assert!(pace_min > base_min);

    close_db_pool(&pool).await;
}

#[tokio::test]
async fn prepare_today_sheets_reuses_creates_difference_force_new_and_respects_timezones() {
    // 2026-12-18 01:30:00 UTC:
    // - em UTC-3 (-180): 2026-12-17 22:30 (dia local D)
    // - em UTC (0):      2026-12-18 01:30 (dia local D+1)
    // - em UTC+14 (+840): 2026-12-18 15:30 (dia local D+1)
    let ts_before_brt_midnight: i64 = 1_797_557_400;
    let (_dir, _db_path, pool, services, clock) =
        setup_services_at(ts_before_brt_midnight, 202).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "ReusoAluno".into(),
            birth_year: Some(2015),
        })
        .await
        .expect("student");

    // 1. Trilha bloqueada retorna erro track:locked
    let locked_err = services
        .prepare_today_sheets(&student.id, Track::Fractions, -180, Some(1), false)
        .await
        .unwrap_err();
    assert!(
        locked_err.to_string().contains("[track:locked:fractions]"),
        "esperava erro de trilha bloqueada, obteve: {locked_err}"
    );

    // 2. count inválido (0 ou 6) retorna Validation
    assert!(matches!(
        services
            .prepare_today_sheets(&student.id, Track::Addition, -180, Some(0), false)
            .await,
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        services
            .prepare_today_sheets(&student.id, Track::Addition, -180, Some(6), false)
            .await,
        Err(CoreError::Validation(_))
    ));

    // 3. Cria 2 folhas hoje em BRT (-180)
    let first = services
        .prepare_today_sheets(&student.id, Track::Addition, -180, Some(2), false)
        .await
        .expect("first 2");
    assert_eq!(first.worksheet_ids.len(), 2);

    // 4. Chamar novamente com count=2 reaproveita EXATAMENTE as mesmas 2 (sem criar novas)
    let second = services
        .prepare_today_sheets(&student.id, Track::Addition, -180, Some(2), false)
        .await
        .expect("reuse 2");
    assert_eq!(second.worksheet_ids, first.worksheet_ids);

    // 5. Chamar com count=3 reaproveita as 2 mais antigas e cria apenas 1 diferença
    let third = services
        .prepare_today_sheets(&student.id, Track::Addition, -180, Some(3), false)
        .await
        .expect("reuse 2 + 1");
    assert_eq!(third.worksheet_ids.len(), 3);
    assert_eq!(&third.worksheet_ids[..2], &first.worksheet_ids[..]);
    assert!(!first.worksheet_ids.contains(&third.worksheet_ids[2]));

    // 6. force_new=true cria 2 novas sem reaproveitar
    let forced = services
        .prepare_today_sheets(&student.id, Track::Addition, -180, Some(2), true)
        .await
        .expect("force new");
    assert_eq!(forced.worksheet_ids.len(), 2);
    for id in &forced.worksheet_ids {
        assert!(!third.worksheet_ids.contains(id));
    }

    // 7. Reimpressão continua marcando printed_count
    let printed = services
        .mark_worksheet_printed(&first.worksheet_ids[0])
        .await
        .expect("print");
    assert_eq!(printed.printed_count, 1);

    // 8. Virada do dia em cada fuso (-180, 0, +840)
    // Avança 2h -> 2026-12-18 03:30 UTC (virou o dia em -180, mas NÃO em 0 nem em +840)
    clock.advance_seconds(2 * 3600);
    let after_brt_midnight = services
        .prepare_today_sheets(&student.id, Track::Addition, -180, Some(1), false)
        .await
        .expect("brt next day");
    assert!(
        !third
            .worksheet_ids
            .contains(&after_brt_midnight.worksheet_ids[0]),
        "em tz=-180 virou o dia local, não deve reaproveitar folhas de ontem"
    );

    // Em tz=0 (UTC), as folhas criadas em 01:30 UTC ainda são do MESMO dia local (2026-12-18)
    let same_day_utc = services
        .prepare_today_sheets(&student.id, Track::Addition, 0, Some(1), false)
        .await
        .expect("utc same day");
    assert_eq!(same_day_utc.worksheet_ids[0], first.worksheet_ids[0]);

    // Em tz=+840 (UTC+14), avançando +8h -> 11:30 UTC = 01:30 do dia seguinte em +840
    clock.advance_seconds(8 * 3600);
    let next_day_plus14 = services
        .prepare_today_sheets(&student.id, Track::Addition, 840, Some(1), false)
        .await
        .expect("+840 next day");
    assert!(
        !third
            .worksheet_ids
            .contains(&next_day_plus14.worksheet_ids[0])
            && next_day_plus14.worksheet_ids[0] != after_brt_midnight.worksheet_ids[0],
        "em tz=+840 virou o dia local, deve criar folha nova"
    );

    let add01 = StageId::new(Track::Addition, 1).expect("add.01");
    let pending = services
        .list_worksheets(&student.id, Some(WorksheetStatus::Pending))
        .await
        .expect("list");
    assert!(pending.iter().all(|w| w.stage_id.as_ref() == Some(&add01)));

    close_db_pool(&pool).await;
}

#[tokio::test]
async fn panel_overrides_validation_extra_sheet_and_backup_restore_roundtrip() {
    let day0: i64 = 1_797_600_000;
    let (dir, db_path, pool, services, _clock) = setup_services_at(day0, 303).await;
    let student = services
        .create_student(&CreateStudentInput {
            name: "OverrideAluno".into(),
            birth_year: Some(2016),
        })
        .await
        .expect("student");
    services
        .setup_parent_pin("4321", "4321")
        .await
        .expect("pin");
    let unlock = services.unlock_parent_panel("4321").await.expect("unlock");

    // Token inválido rejeitado
    let bad_tok_err = services
        .set_track_sheets_per_day("token-falso", &student.id, Track::Addition, Some(2))
        .await
        .unwrap_err();
    assert!(
        bad_tok_err
            .to_string()
            .contains("[panel:parent_session_expired]"),
        "esperava erro de sessão expirada, obteve: {bad_tok_err}"
    );

    // Valor > 5 rejeitado
    assert!(matches!(
        services
            .set_track_sheets_per_day(&unlock.token, &student.id, Track::Addition, Some(6))
            .await,
        Err(CoreError::Validation(_))
    ));

    // Ajusta daily_block_count para 5 e overrides: Addition=0, Subtraction=4
    assert_eq!(services.set_daily_block_count(5).await.expect("daily 5"), 5);
    assert_eq!(
        services
            .set_track_sheets_per_day(&unlock.token, &student.id, Track::Addition, Some(0))
            .await
            .expect("add 0"),
        Some(0)
    );
    assert_eq!(
        services
            .set_track_sheets_per_day(&unlock.token, &student.id, Track::Subtraction, Some(4))
            .await
            .expect("sub 4"),
        Some(4)
    );

    let plan = services
        .get_paper_plan(&student.id, -180)
        .await
        .expect("plan");
    assert_eq!(plan.daily_block_count, 5);
    let add = plan
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .unwrap();
    let sub = plan
        .tracks
        .iter()
        .find(|t| t.track == Track::Subtraction)
        .unwrap();
    assert_eq!(add.source, PaperPlanSource::Parent);
    assert_eq!(add.suggested_sheets, 0);
    assert_eq!(add.manual_sheets, Some(0));
    assert_eq!(sub.source, PaperPlanSource::Parent);
    assert_eq!(sub.suggested_sheets, 4);

    // Com manual=0 e count=None ("Imprimir 1 extra"), prepara 1 folha
    let extra = services
        .prepare_today_sheets(&student.id, Track::Addition, -180, None, false)
        .await
        .expect("extra 1");
    assert_eq!(extra.worksheet_ids.len(), 1);

    // Exporta backup, altera settings no banco vivo, restaura e verifica preservação exata
    let backup_file = dir.path.join("paper-plan-backup.db");
    services
        .export_backup_to(&backup_file)
        .await
        .expect("export backup");

    services.set_daily_block_count(2).await.expect("daily 2");
    services
        .set_track_sheets_per_day(&unlock.token, &student.id, Track::Subtraction, None)
        .await
        .expect("clear sub");

    let candidate = services
        .register_restore_candidate_authorized(backup_file.clone(), Some(&unlock.token))
        .await
        .expect("candidate");
    services
        .stage_restore_from_token_authorized(&candidate.token, Some(&unlock.token))
        .await
        .expect("stage");

    close_db_pool(&pool).await;
    let outcome = apply_pending_restore(&db_path).await.expect("apply");
    assert_eq!(outcome, RestoreOutcome::Applied);

    let pool2 = init_db(&db_path).await.expect("reopen");
    let bundle2 = SqliteStore::with_db_path(pool2.clone(), db_path.clone()).into_bundle();
    let services2 = CoreServices::with_seed_and_clock(
        bundle2,
        Arc::new(FixedSeedSource::stepping(404)),
        Arc::new(FixedClock::new(day0)),
    );

    let restored_plan = services2
        .get_paper_plan(&student.id, -180)
        .await
        .expect("restored plan");
    assert_eq!(restored_plan.daily_block_count, 5);
    let restored_add = restored_plan
        .tracks
        .iter()
        .find(|t| t.track == Track::Addition)
        .unwrap();
    let restored_sub = restored_plan
        .tracks
        .iter()
        .find(|t| t.track == Track::Subtraction)
        .unwrap();
    assert_eq!(restored_add.manual_sheets, Some(0));
    assert_eq!(restored_add.source, PaperPlanSource::Parent);
    assert_eq!(restored_sub.manual_sheets, Some(4));
    assert_eq!(restored_sub.source, PaperPlanSource::Parent);

    close_db_pool(&pool2).await;
}
