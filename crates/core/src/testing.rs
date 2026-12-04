use crate::domain::{
    AttemptRecord, BlockOrigin, BlockResultRecord, CreateAuditLogInput, SessionOrigin,
    SessionRecord, Setting, Student, StudentProgressRecord, WorksheetKind, WorksheetRecord,
    WorksheetStatus,
};
use crate::engine::{StageId, Track, ENGINE_VERSION};
use crate::error::CoreError;
use crate::progress::Outcome;
use crate::services::{CoreServices, SETTING_THEME_PREFERENCE};
use crate::store::{run_in_tx, StoreBundle, TransactionPolicy};
use chrono::Utc;
use std::future::Future;
use uuid::Uuid;

fn assert_uuid_v7(id: &str) {
    let parsed = Uuid::parse_str(id).expect("ID deve ser UUID válido");
    assert_eq!(
        parsed.get_version_num(),
        7,
        "ID deve ser UUID v7, recebido: {id}"
    );
}

fn assert_utc_rfc3339(ts: &str) {
    let parsed = chrono::DateTime::parse_from_rfc3339(ts).expect("Timestamp deve ser ISO-8601");
    assert_eq!(
        parsed.offset().local_minus_utc(),
        0,
        "Timestamp deve estar em UTC: {ts}"
    );
}

/// 1. Contrato de StudentStore: CRUD, UUID v7, timestamps UTC, soft-delete e índice único parcial em `name`.
pub async fn contract_student_store(stores: &StoreBundle) {
    let now = Utc::now().to_rfc3339();
    let student_id = Uuid::now_v7().to_string();
    let created = stores
        .students
        .create(&Student {
            id: student_id.clone(),
            name: "Lucas".to_string(),
            birth_year: Some(2015),
            active: true,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        })
        .await
        .expect("Falha ao criar aluno inicial");

    assert_uuid_v7(&created.id);
    assert_utc_rfc3339(&created.created_at);
    assert_utc_rfc3339(&created.updated_at);
    assert_eq!(created.name, "Lucas");
    assert_eq!(created.birth_year, Some(2015));
    assert!(created.active);
    assert!(created.deleted_at.is_none());

    // Busca por ID e por nome
    let by_id = stores
        .students
        .find_by_id(&student_id)
        .await
        .expect("find_by_id falhou")
        .expect("aluno deveria existir");
    assert_eq!(by_id.id, student_id);

    let by_name = stores
        .students
        .find_by_name("Lucas")
        .await
        .expect("find_by_name falhou")
        .expect("aluno deveria ser encontrado por nome");
    assert_eq!(by_name.id, student_id);

    // Índice único parcial impede duplicidade de nome entre registros ativos (não deletados)
    let dup_res = stores
        .students
        .create(&Student {
            id: Uuid::now_v7().to_string(),
            name: "lucas".to_string(),
            birth_year: Some(2014),
            active: true,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        })
        .await;
    assert!(
        matches!(dup_res, Err(CoreError::Conflict(_))),
        "Nome duplicado ativo deve retornar Conflict, recebido: {dup_res:?}"
    );

    // Atualização
    let updated_at = Utc::now().to_rfc3339();
    let updated = stores
        .students
        .update(&Student {
            id: student_id.clone(),
            name: "Lucas Silva".to_string(),
            birth_year: Some(2015),
            active: false,
            created_at: created.created_at.clone(),
            updated_at,
            deleted_at: None,
        })
        .await
        .expect("update falhou");
    assert_eq!(updated.name, "Lucas Silva");
    assert!(!updated.active);

    let active_only = stores
        .students
        .list(false)
        .await
        .expect("list(false) falhou");
    assert!(active_only.is_empty());

    let with_inactive = stores.students.list(true).await.expect("list(true) falhou");
    assert_eq!(with_inactive.len(), 1);
    assert_eq!(
        stores
            .students
            .count_active()
            .await
            .expect("count_active falhou"),
        0
    );

    // Soft-delete esconde o aluno e libera o nome no índice único parcial
    let deleted_at = Utc::now().to_rfc3339();
    stores
        .students
        .soft_delete(&student_id, &deleted_at)
        .await
        .expect("soft_delete falhou");

    assert!(stores
        .students
        .find_by_id(&student_id)
        .await
        .expect("find_by_id pós-delete falhou")
        .is_none());
    assert!(stores
        .students
        .list(true)
        .await
        .expect("list(true) pós-delete falhou")
        .is_empty());

    let recreated_now = Utc::now().to_rfc3339();
    let recreated = stores
        .students
        .create(&Student {
            id: Uuid::now_v7().to_string(),
            name: "Lucas Silva".to_string(),
            birth_year: Some(2015),
            active: true,
            created_at: recreated_now.clone(),
            updated_at: recreated_now,
            deleted_at: None,
        })
        .await
        .expect("Recriação com mesmo nome após soft-delete deve ser permitida pelo índice parcial");
    assert_ne!(recreated.id, student_id);
    assert_eq!(
        stores
            .students
            .count_active()
            .await
            .expect("count_active pós-recriação falhou"),
        1
    );
}

/// 2. Contrato de SettingStore: get, upsert idempotente por `setting_key`, list e delete.
pub async fn contract_setting_store(stores: &StoreBundle) {
    assert!(stores
        .settings
        .get("ui.theme_preference")
        .await
        .expect("get inexistente falhou")
        .is_none());

    let now = Utc::now().to_rfc3339();
    let saved = stores
        .settings
        .set(&Setting {
            id: Uuid::now_v7().to_string(),
            setting_key: "ui.theme_preference".to_string(),
            setting_value: "light".to_string(),
            created_at: now.clone(),
            updated_at: now,
        })
        .await
        .expect("set inicial falhou");
    assert_uuid_v7(&saved.id);
    assert_eq!(saved.setting_value, "light");

    let later = Utc::now().to_rfc3339();
    let updated = stores
        .settings
        .set(&Setting {
            id: Uuid::now_v7().to_string(),
            setting_key: "ui.theme_preference".to_string(),
            setting_value: "dark".to_string(),
            created_at: later.clone(),
            updated_at: later,
        })
        .await
        .expect("upsert falhou");
    assert_eq!(updated.id, saved.id, "Upsert deve preservar o id original");
    assert_eq!(updated.setting_value, "dark");

    let fetched = stores
        .settings
        .get("ui.theme_preference")
        .await
        .expect("get pós-upsert falhou")
        .expect("setting deveria existir");
    assert_eq!(fetched.setting_value, "dark");

    let all = stores.settings.list().await.expect("list falhou");
    assert_eq!(all.len(), 1);

    stores
        .settings
        .delete("ui.theme_preference")
        .await
        .expect("delete falhou");
    assert!(stores
        .settings
        .get("ui.theme_preference")
        .await
        .expect("get pós-delete falhou")
        .is_none());
}

/// 3. Contrato de AuditStore: gravação com UUID v7 + UTC e listagem recente.
pub async fn contract_audit_store(stores: &StoreBundle) {
    let first = stores
        .audit
        .record(&CreateAuditLogInput {
            action: "app.boot".to_string(),
            entity: "system".to_string(),
            entity_id: None,
        })
        .await
        .expect("record 1 falhou");
    assert_uuid_v7(&first.id);
    assert_utc_rfc3339(&first.created_at);

    let second = stores
        .audit
        .record(&CreateAuditLogInput {
            action: "setting.updated".to_string(),
            entity: "setting".to_string(),
            entity_id: Some(Uuid::now_v7().to_string()),
        })
        .await
        .expect("record 2 falhou");
    assert_uuid_v7(&second.id);

    let recent = stores
        .audit
        .list_recent(10)
        .await
        .expect("list_recent falhou");
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0].id, second.id);
    assert_eq!(recent[1].id, first.id);
}

/// 4. Contrato transacional: commit persiste tudo e rollback reverte todas as escritas.
pub async fn contract_transactions_and_services(stores: &StoreBundle) {
    let tx_manager = stores
        .tx_manager
        .as_ref()
        .expect("Store deve expor TransactionManager");

    // 4a. Rollback garantido em erro no meio da transação
    let rollback_result: crate::Result<()> =
        run_in_tx(tx_manager.as_ref(), &TransactionPolicy::default(), |tx| {
            Box::pin(async move {
                let now = Utc::now().to_rfc3339();
                tx.students()
                    .create(&Student {
                        id: Uuid::now_v7().to_string(),
                        name: "Aluno Rollback".to_string(),
                        birth_year: Some(2015),
                        active: true,
                        created_at: now.clone(),
                        updated_at: now,
                        deleted_at: None,
                    })
                    .await?;
                tx.audit()
                    .record(&CreateAuditLogInput {
                        action: "student.temp".to_string(),
                        entity: "student".to_string(),
                        entity_id: None,
                    })
                    .await?;
                Err(CoreError::Validation(
                    "Falha simulada para provar rollback".to_string(),
                ))
            })
        })
        .await;
    assert!(matches!(rollback_result, Err(CoreError::Validation(_))));
    assert!(
        stores
            .students
            .find_by_name("Aluno Rollback")
            .await
            .expect("consulta pós-rollback falhou")
            .is_none(),
        "Aluno criado antes do erro na transação NÃO pode persistir após rollback"
    );
    let audits_after_rollback = stores
        .audit
        .list_recent(20)
        .await
        .expect("auditoria pós-rollback falhou");
    assert!(
        !audits_after_rollback
            .iter()
            .any(|a| a.action == "student.temp"),
        "Audit log gravado antes do erro na transação NÃO pode persistir após rollback"
    );

    // 4b. CoreServices grava setting + audit_log atomicamente e devolve AppStatus consistente
    let services = CoreServices::new(stores.clone());
    let saved = services
        .set_setting(SETTING_THEME_PREFERENCE, "dark")
        .await
        .expect("set_setting falhou");
    assert_eq!(saved.setting_value, "dark");

    let status = services
        .get_app_status("0.1.0")
        .await
        .expect("get_app_status falhou");
    assert!(status.database_ready);
    assert_eq!(status.app_version, "0.1.0");
    assert_eq!(status.theme_preference.as_deref(), Some("dark"));

    let audits = services
        .list_recent_audit_logs(10)
        .await
        .expect("list_recent_audit_logs falhou");
    assert!(audits.iter().any(
        |a| a.action == "setting.updated" && a.entity_id.as_deref() == Some(saved.id.as_str())
    ));
}

/// 5. Contrato de ProgressStore e BlockStore: upsert idempotente, FK, ordenação e rollback no 10º attempt.
pub async fn contract_progress_and_blocks(stores: &StoreBundle) {
    let now = Utc::now().to_rfc3339();
    let student_id = Uuid::now_v7().to_string();
    stores
        .students
        .create(&Student {
            id: student_id.clone(),
            name: "Helena".to_string(),
            birth_year: Some(2015),
            active: true,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        })
        .await
        .expect("create student");

    // 5a. FK rejeita progresso para aluno inexistente
    let fk_err = stores
        .progress
        .upsert(&StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: Uuid::now_v7().to_string(),
            track: Track::Addition,
            current_stage_id: StageId::new(Track::Addition, 1).expect("add.01"),
            consecutive_approvals: 0,
            time_goal_tightened: false,
            placed_by_placement: false,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        })
        .await;
    assert!(
        matches!(fk_err, Err(CoreError::Validation(_))),
        "FK de student_progress deveria retornar Validation, recebido: {fk_err:?}"
    );

    // 5b. Upsert idempotente preserva ID original e atualiza campos
    let first_prog = stores
        .progress
        .upsert(&StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student_id.clone(),
            track: Track::Addition,
            current_stage_id: StageId::new(Track::Addition, 2).expect("add.02"),
            consecutive_approvals: 1,
            time_goal_tightened: false,
            placed_by_placement: false,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        })
        .await
        .expect("upsert 1");
    assert_uuid_v7(&first_prog.id);

    let later = Utc::now().to_rfc3339();
    let second_prog = stores
        .progress
        .upsert(&StudentProgressRecord {
            id: Uuid::now_v7().to_string(),
            student_id: student_id.clone(),
            track: Track::Addition,
            current_stage_id: StageId::new(Track::Addition, 3).expect("add.03"),
            consecutive_approvals: 2,
            time_goal_tightened: false,
            placed_by_placement: false,
            created_at: later.clone(),
            updated_at: later.clone(),
            deleted_at: None,
        })
        .await
        .expect("upsert 2");
    assert_eq!(second_prog.id, first_prog.id);
    assert_eq!(
        second_prog.current_stage_id,
        StageId::new(Track::Addition, 3).expect("add.03")
    );
    assert_eq!(second_prog.consecutive_approvals, 2);

    let listed_prog = stores
        .progress
        .list_by_student(&student_id)
        .await
        .expect("list_by_student");
    assert_eq!(listed_prog.len(), 1);

    // 5c. BlockStore: inserção em lote, ordenação por recência e por posição
    let b1_id = Uuid::now_v7().to_string();
    let b1 = stores
        .blocks
        .insert_block_result(&BlockResultRecord {
            id: b1_id.clone(),
            student_id: student_id.clone(),
            track: Track::Addition,
            stage_id: StageId::new(Track::Addition, 1).expect("add.01"),
            origin: BlockOrigin::Screen,
            session_id: None,
            worksheet_id: None,
            seed: "101".to_string(),
            question_count: 2,
            correct_count: 2,
            total_seconds: 10,
            avg_seconds_per_question: 5,
            outcome: Outcome::Advance,
            engine_version: ENGINE_VERSION,
            created_at: "2026-12-03T10:00:00Z".to_string(),
            updated_at: "2026-12-03T10:00:00Z".to_string(),
            deleted_at: None,
        })
        .await
        .expect("insert b1");

    let b2_id = Uuid::now_v7().to_string();
    let b2 = stores
        .blocks
        .insert_block_result(&BlockResultRecord {
            id: b2_id.clone(),
            student_id: student_id.clone(),
            track: Track::Addition,
            stage_id: StageId::new(Track::Addition, 2).expect("add.02"),
            origin: BlockOrigin::Screen,
            session_id: None,
            worksheet_id: None,
            seed: "102".to_string(),
            question_count: 2,
            correct_count: 1,
            total_seconds: 15,
            avg_seconds_per_question: 7,
            outcome: Outcome::Repeat,
            engine_version: ENGINE_VERSION,
            created_at: "2026-12-03T10:05:00Z".to_string(),
            updated_at: "2026-12-03T10:05:00Z".to_string(),
            deleted_at: None,
        })
        .await
        .expect("insert b2");

    let recent = stores
        .blocks
        .list_recent_blocks(&student_id, Some(Track::Addition), 10)
        .await
        .expect("list_recent_blocks");
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0].id, b2.id);
    assert_eq!(recent[1].id, b1.id);

    stores
        .blocks
        .insert_attempts(&[
            AttemptRecord {
                id: Uuid::now_v7().to_string(),
                block_result_id: b1_id.clone(),
                student_id: student_id.clone(),
                stage_id: StageId::new(Track::Addition, 1).expect("add.01"),
                origin: BlockOrigin::Screen,
                position: 2,
                prompt: "2 + 2".to_string(),
                expected_answer: "4".to_string(),
                given_answer: Some("4".to_string()),
                is_correct: true,
                elapsed_ms: Some(1500),
                error_tag: None,
                created_at: now.clone(),
                updated_at: now.clone(),
                deleted_at: None,
            },
            AttemptRecord {
                id: Uuid::now_v7().to_string(),
                block_result_id: b1_id.clone(),
                student_id: student_id.clone(),
                stage_id: StageId::new(Track::Addition, 1).expect("add.01"),
                origin: BlockOrigin::Screen,
                position: 1,
                prompt: "1 + 1".to_string(),
                expected_answer: "2".to_string(),
                given_answer: Some("2".to_string()),
                is_correct: true,
                elapsed_ms: Some(1200),
                error_tag: None,
                created_at: now.clone(),
                updated_at: now.clone(),
                deleted_at: None,
            },
        ])
        .await
        .expect("insert_attempts");

    let attempts = stores
        .blocks
        .list_attempts(&b1_id)
        .await
        .expect("list_attempts");
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].position, 1);
    assert_eq!(attempts[1].position, 2);

    // 5d. Rollback transacional: falha ao inserir o 10º attempt mantém block_result, attempts e progress intactos
    let tx_manager = stores
        .tx_manager
        .as_ref()
        .expect("Store deve expor TransactionManager");
    let failing_block_id = Uuid::now_v7().to_string();
    let sid_clone = student_id.clone();
    let fbid_clone = failing_block_id.clone();
    let now_clone = now.clone();

    let tx_res: crate::Result<()> = run_in_tx(
        tx_manager.as_ref(),
        &TransactionPolicy::default(),
        move |tx| {
            let sid = sid_clone.clone();
            let fbid = fbid_clone.clone();
            let ts = now_clone.clone();
            Box::pin(async move {
                tx.blocks()
                    .insert_block_result(&BlockResultRecord {
                        id: fbid.clone(),
                        student_id: sid.clone(),
                        track: Track::Addition,
                        stage_id: StageId::new(Track::Addition, 3).expect("add.03"),
                        origin: BlockOrigin::Screen,
                        session_id: None,
                        worksheet_id: None,
                        seed: "999".to_string(),
                        question_count: 10,
                        correct_count: 10,
                        total_seconds: 50,
                        avg_seconds_per_question: 5,
                        outcome: Outcome::Advance,
                        engine_version: ENGINE_VERSION,
                        created_at: ts.clone(),
                        updated_at: ts.clone(),
                        deleted_at: None,
                    })
                    .await?;

                tx.progress()
                    .upsert(&StudentProgressRecord {
                        id: Uuid::now_v7().to_string(),
                        student_id: sid.clone(),
                        track: Track::Addition,
                        current_stage_id: StageId::new(Track::Addition, 4).expect("add.04"),
                        consecutive_approvals: 3,
                        time_goal_tightened: true,
                        placed_by_placement: false,
                        created_at: ts.clone(),
                        updated_at: ts.clone(),
                        deleted_at: None,
                    })
                    .await?;

                // 9 attempts válidos + 10º attempt com position duplicada (viola índice único parcial)
                let mut batch = Vec::with_capacity(10);
                for pos in 1..=9_u32 {
                    batch.push(AttemptRecord {
                        id: Uuid::now_v7().to_string(),
                        block_result_id: fbid.clone(),
                        student_id: sid.clone(),
                        stage_id: StageId::new(Track::Addition, 3).expect("add.03"),
                        origin: BlockOrigin::Screen,
                        position: pos,
                        prompt: format!("10 + {pos}"),
                        expected_answer: format!("{}", 10 + pos),
                        given_answer: Some(format!("{}", 10 + pos)),
                        is_correct: true,
                        elapsed_ms: Some(1000),
                        error_tag: None,
                        created_at: ts.clone(),
                        updated_at: ts.clone(),
                        deleted_at: None,
                    });
                }
                batch.push(AttemptRecord {
                    id: Uuid::now_v7().to_string(),
                    block_result_id: fbid.clone(),
                    student_id: sid.clone(),
                    stage_id: StageId::new(Track::Addition, 3).expect("add.03"),
                    origin: BlockOrigin::Screen,
                    position: 9, // Duplicada propositalmente no 10º item!
                    prompt: "10 + 9".to_string(),
                    expected_answer: "19".to_string(),
                    given_answer: Some("19".to_string()),
                    is_correct: true,
                    elapsed_ms: Some(1000),
                    error_tag: None,
                    created_at: ts.clone(),
                    updated_at: ts,
                    deleted_at: None,
                });

                tx.blocks().insert_attempts(&batch).await?;
                Ok(())
            })
        },
    )
    .await;

    assert!(
        tx_res.is_err(),
        "Transação com 10º attempt inválido deve falhar"
    );

    // Confirma rollback integral: block_result, attempts e progress intactos
    let recent_after = stores
        .blocks
        .list_recent_blocks(&student_id, Some(Track::Addition), 10)
        .await
        .expect("recent_after");
    assert_eq!(recent_after.len(), 2);
    assert!(!recent_after.iter().any(|b| b.id == failing_block_id));

    let attempts_after = stores
        .blocks
        .list_attempts(&failing_block_id)
        .await
        .expect("attempts_after");
    assert!(attempts_after.is_empty());

    let prog_after = stores
        .progress
        .get_by_student_and_track(&student_id, Track::Addition)
        .await
        .expect("prog_after")
        .expect("progress should still exist");
    assert_eq!(
        prog_after.current_stage_id,
        StageId::new(Track::Addition, 3).expect("add.03")
    );
    assert_eq!(prog_after.consecutive_approvals, 2);
    assert!(!prog_after.time_goal_tightened);
}

/// 6. Contrato de SessionStore: criação com UUID v7, FK, ordenação por aluno, update_ended_at e rollback.
pub async fn contract_session_store(stores: &StoreBundle) {
    let now = Utc::now().to_rfc3339();
    let student_id = Uuid::now_v7().to_string();
    stores
        .students
        .create(&Student {
            id: student_id.clone(),
            name: "Sofia".to_string(),
            birth_year: Some(2016),
            active: true,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        })
        .await
        .expect("create student for session contract");

    // 6a. FK rejeita sessão para aluno inexistente
    let fk_err = stores
        .sessions
        .create(&SessionRecord {
            id: Uuid::now_v7().to_string(),
            student_id: Uuid::now_v7().to_string(),
            started_at: "2026-12-03T12:00:00Z".to_string(),
            ended_at: Some("2026-12-03T12:00:00Z".to_string()),
            origin: SessionOrigin::Screen,
            created_at: "2026-12-03T12:00:00Z".to_string(),
            updated_at: "2026-12-03T12:00:00Z".to_string(),
            deleted_at: None,
        })
        .await;
    assert!(
        matches!(fk_err, Err(CoreError::Validation(_))),
        "FK de session deveria retornar Validation, recebido: {fk_err:?}"
    );

    // 6b. Criação, busca por ID e listagem ordenada do mais recente para o mais antigo
    let s1_id = Uuid::now_v7().to_string();
    let s1 = stores
        .sessions
        .create(&SessionRecord {
            id: s1_id.clone(),
            student_id: student_id.clone(),
            started_at: "2026-12-02T14:00:00Z".to_string(),
            ended_at: Some("2026-12-02T14:10:00Z".to_string()),
            origin: SessionOrigin::Screen,
            created_at: "2026-12-02T14:00:00Z".to_string(),
            updated_at: "2026-12-02T14:10:00Z".to_string(),
            deleted_at: None,
        })
        .await
        .expect("create session 1");
    assert_uuid_v7(&s1.id);

    let s2_id = Uuid::now_v7().to_string();
    let s2 = stores
        .sessions
        .create(&SessionRecord {
            id: s2_id.clone(),
            student_id: student_id.clone(),
            started_at: "2026-12-03T14:00:00Z".to_string(),
            ended_at: Some("2026-12-03T14:05:00Z".to_string()),
            origin: SessionOrigin::Screen,
            created_at: "2026-12-03T14:00:00Z".to_string(),
            updated_at: "2026-12-03T14:05:00Z".to_string(),
            deleted_at: None,
        })
        .await
        .expect("create session 2");

    let fetched = stores
        .sessions
        .find_by_id(&s2_id)
        .await
        .expect("find_by_id")
        .expect("session 2 exists");
    assert_eq!(fetched.id, s2.id);

    let updated = stores
        .sessions
        .update_ended_at(&s2_id, "2026-12-03T14:25:00Z", "2026-12-03T14:25:00Z")
        .await
        .expect("update_ended_at");
    assert_eq!(updated.ended_at.as_deref(), Some("2026-12-03T14:25:00Z"));

    let listed = stores
        .sessions
        .list_by_student(&student_id)
        .await
        .expect("list_by_student");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].id, s2_id);
    assert_eq!(listed[1].id, s1_id);

    // 6c. update_ended_at em ID inexistente retorna NotFound
    let missing_err = stores
        .sessions
        .update_ended_at(
            &Uuid::now_v7().to_string(),
            "2026-12-03T15:00:00Z",
            "2026-12-03T15:00:00Z",
        )
        .await;
    assert!(matches!(missing_err, Err(CoreError::NotFound(_))));

    // 6d. Rollback de sessão criada dentro de transação abortada
    let tx_manager = stores
        .tx_manager
        .as_ref()
        .expect("Store deve expor TransactionManager");
    let sid_clone = student_id.clone();
    let tx_res: crate::Result<()> = run_in_tx(
        tx_manager.as_ref(),
        &TransactionPolicy::default(),
        move |tx| {
            let sid = sid_clone.clone();
            Box::pin(async move {
                tx.sessions()
                    .create(&SessionRecord {
                        id: Uuid::now_v7().to_string(),
                        student_id: sid,
                        started_at: "2026-12-04T10:00:00Z".to_string(),
                        ended_at: Some("2026-12-04T10:00:00Z".to_string()),
                        origin: SessionOrigin::Screen,
                        created_at: "2026-12-04T10:00:00Z".to_string(),
                        updated_at: "2026-12-04T10:00:00Z".to_string(),
                        deleted_at: None,
                    })
                    .await?;
                Err(CoreError::Validation("Rollback de sessão".to_string()))
            })
        },
    )
    .await;
    assert!(matches!(tx_res, Err(CoreError::Validation(_))));
    let after_rollback = stores
        .sessions
        .list_by_student(&student_id)
        .await
        .expect("list_by_student after rollback");
    assert_eq!(after_rollback.len(), 2);
}

/// 7. Contrato de WorksheetStore: único parcial de short_code, sequência inclusive soft-deleted, FK, ordenação, soft-delete ignorado e rollback.
pub async fn contract_worksheet_store(stores: &StoreBundle) {
    let now = Utc::now().to_rfc3339();
    let student_id = Uuid::now_v7().to_string();
    stores
        .students
        .create(&Student {
            id: student_id.clone(),
            name: "Mateus".to_string(),
            birth_year: Some(2016),
            active: true,
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        })
        .await
        .expect("create student for worksheet contract");

    assert_eq!(
        stores
            .worksheets
            .next_short_number()
            .await
            .expect("initial next_short_number"),
        1
    );

    // 7a. FK rejeita folha para aluno inexistente
    let fk_err = stores
        .worksheets
        .insert(&WorksheetRecord {
            id: Uuid::now_v7().to_string(),
            short_code: "F-0001".to_string(),
            student_id: Uuid::now_v7().to_string(),
            track: Track::Addition,
            stage_id: Some(StageId::new(Track::Addition, 1).expect("add.01")),
            kind: WorksheetKind::Practice,
            question_count: 20,
            seed: "1".to_string(),
            engine_version: ENGINE_VERSION,
            items_json: "{}".to_string(),
            status: WorksheetStatus::Pending,
            printed_count: 0,
            graded_at: None,
            total_seconds: None,
            created_at: "2026-12-03T10:00:00Z".to_string(),
            updated_at: "2026-12-03T10:00:00Z".to_string(),
            deleted_at: None,
        })
        .await;
    assert!(
        matches!(fk_err, Err(CoreError::Validation(_))),
        "FK de worksheet deveria retornar Validation, recebido: {fk_err:?}"
    );

    // 7b. Inserção, único parcial de short_code e sequência
    let w1_id = Uuid::now_v7().to_string();
    let w1 = stores
        .worksheets
        .insert(&WorksheetRecord {
            id: w1_id.clone(),
            short_code: "F-0001".to_string(),
            student_id: student_id.clone(),
            track: Track::Addition,
            stage_id: Some(StageId::new(Track::Addition, 1).expect("add.01")),
            kind: WorksheetKind::Practice,
            question_count: 20,
            seed: "10".to_string(),
            engine_version: ENGINE_VERSION,
            items_json: "{}".to_string(),
            status: WorksheetStatus::Pending,
            printed_count: 0,
            graded_at: None,
            total_seconds: None,
            created_at: "2026-12-03T10:00:00Z".to_string(),
            updated_at: "2026-12-03T10:00:00Z".to_string(),
            deleted_at: None,
        })
        .await
        .expect("insert w1");
    assert_uuid_v7(&w1.id);

    // short_code duplicado ativo => Conflict
    let dup_err = stores
        .worksheets
        .insert(&WorksheetRecord {
            id: Uuid::now_v7().to_string(),
            short_code: "F-0001".to_string(),
            student_id: student_id.clone(),
            track: Track::Addition,
            stage_id: Some(StageId::new(Track::Addition, 1).expect("add.01")),
            kind: WorksheetKind::Practice,
            question_count: 20,
            seed: "11".to_string(),
            engine_version: ENGINE_VERSION,
            items_json: "{}".to_string(),
            status: WorksheetStatus::Pending,
            printed_count: 0,
            graded_at: None,
            total_seconds: None,
            created_at: "2026-12-03T10:01:00Z".to_string(),
            updated_at: "2026-12-03T10:01:00Z".to_string(),
            deleted_at: None,
        })
        .await;
    assert!(matches!(dup_err, Err(CoreError::Conflict(_))));

    let w2_id = Uuid::now_v7().to_string();
    stores
        .worksheets
        .insert(&WorksheetRecord {
            id: w2_id.clone(),
            short_code: "F-9999".to_string(),
            student_id: student_id.clone(),
            track: Track::Subtraction,
            stage_id: Some(StageId::new(Track::Subtraction, 2).expect("sub.02")),
            kind: WorksheetKind::Practice,
            question_count: 20,
            seed: "12".to_string(),
            engine_version: ENGINE_VERSION,
            items_json: "{}".to_string(),
            status: WorksheetStatus::Pending,
            printed_count: 0,
            graded_at: None,
            total_seconds: None,
            created_at: "2026-12-03T10:05:00Z".to_string(),
            updated_at: "2026-12-03T10:05:00Z".to_string(),
            deleted_at: None,
        })
        .await
        .expect("insert w2 F-9999");

    // Sequência numérica (não lexicográfica): 9999 -> 10000
    assert_eq!(
        stores
            .worksheets
            .next_short_number()
            .await
            .expect("next after 9999"),
        10_000
    );

    // 7c. Ordenação (mais recente primeiro), incremento de printed_count, mark_graded e filtro por status
    let all = stores
        .worksheets
        .list_by_student(&student_id, None)
        .await
        .expect("list all");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].id, w2_id);
    assert_eq!(all[1].id, w1_id);

    let printed = stores
        .worksheets
        .increment_printed_count(&w1_id, "2026-12-03T10:06:00Z")
        .await
        .expect("increment_printed_count");
    assert_eq!(printed.printed_count, 1);

    let graded = stores
        .worksheets
        .mark_graded(
            &w1_id,
            "2026-12-03T10:10:00Z",
            Some(120),
            "2026-12-03T10:10:00Z",
        )
        .await
        .expect("mark_graded");
    assert_eq!(graded.status, WorksheetStatus::Graded);
    assert_eq!(graded.total_seconds, Some(120));

    let pending_only = stores
        .worksheets
        .list_by_student(&student_id, Some(WorksheetStatus::Pending))
        .await
        .expect("list pending");
    assert_eq!(pending_only.len(), 1);
    assert_eq!(pending_only[0].id, w2_id);

    // 7d. Soft-delete oculta das consultas mas next_short_number ainda respeita o maior número existente
    stores
        .worksheets
        .soft_delete(&w2_id, "2026-12-03T10:15:00Z")
        .await
        .expect("soft_delete w2");
    assert!(stores
        .worksheets
        .find_by_id(&w2_id)
        .await
        .expect("find soft-deleted")
        .is_none());
    assert_eq!(
        stores
            .worksheets
            .next_short_number()
            .await
            .expect("next after soft-delete"),
        10_000
    );

    // 7e. Rollback transacional reverte inserção de folha
    let tx_manager = stores
        .tx_manager
        .as_ref()
        .expect("Store deve expor TransactionManager");
    let sid_clone = student_id.clone();
    let tx_res: crate::Result<()> = run_in_tx(
        tx_manager.as_ref(),
        &TransactionPolicy::default(),
        move |tx| {
            let sid = sid_clone.clone();
            Box::pin(async move {
                tx.worksheets()
                    .insert(&WorksheetRecord {
                        id: Uuid::now_v7().to_string(),
                        short_code: "F-10000".to_string(),
                        student_id: sid,
                        track: Track::Division,
                        stage_id: None,
                        kind: WorksheetKind::Placement,
                        question_count: 20,
                        seed: "99".to_string(),
                        engine_version: ENGINE_VERSION,
                        items_json: "{}".to_string(),
                        status: WorksheetStatus::Pending,
                        printed_count: 0,
                        graded_at: None,
                        total_seconds: None,
                        created_at: "2026-12-03T10:20:00Z".to_string(),
                        updated_at: "2026-12-03T10:20:00Z".to_string(),
                        deleted_at: None,
                    })
                    .await?;
                Err(CoreError::Validation("Rollback de folha".to_string()))
            })
        },
    )
    .await;
    assert!(matches!(tx_res, Err(CoreError::Validation(_))));
    assert_eq!(
        stores
            .worksheets
            .list_by_student(&student_id, None)
            .await
            .expect("after rollback")
            .len(),
        1
    );
}

/// Suíte genérica de testes de contrato para qualquer implementação de StoreBundle.
pub async fn run_store_contract_suite<F, Fut>(make_store: F)
where
    F: Fn() -> Fut,
    Fut: Future<Output = StoreBundle>,
{
    let s1 = make_store().await;
    contract_student_store(&s1).await;

    let s2 = make_store().await;
    contract_setting_store(&s2).await;

    let s3 = make_store().await;
    contract_audit_store(&s3).await;

    let s4 = make_store().await;
    contract_transactions_and_services(&s4).await;

    let s5 = make_store().await;
    contract_progress_and_blocks(&s5).await;

    let s6 = make_store().await;
    contract_session_store(&s6).await;

    let s7 = make_store().await;
    contract_worksheet_store(&s7).await;
}
