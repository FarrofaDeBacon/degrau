use crate::domain::{CreateAuditLogInput, Setting, Student};
use crate::error::CoreError;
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
}
