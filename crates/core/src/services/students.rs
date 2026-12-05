use crate::domain::{CreateAuditLogInput, CreateStudentInput, Setting, Student};
use crate::error::{CoreError, Result};
use crate::services::clock::format_utc_rfc3339;
use crate::services::CoreServices;
use crate::store::{run_in_tx, TransactionPolicy};
use uuid::Uuid;

pub const SETTING_CURRENT_STUDENT_ID: &str = "current_student_id";
pub const STUDENT_NAME_MIN_CHARS: usize = 1;
pub const STUDENT_NAME_MAX_CHARS: usize = 40;
pub const STUDENT_BIRTH_YEAR_MIN: i32 = 2000;
pub const STUDENT_BIRTH_YEAR_MAX: i32 = 2100;

pub fn validate_student_name(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if !(STUDENT_NAME_MIN_CHARS..=STUDENT_NAME_MAX_CHARS).contains(&count) {
        return Err(CoreError::Validation(format!(
            "O nome do aluno deve ter entre {STUDENT_NAME_MIN_CHARS} e {STUDENT_NAME_MAX_CHARS} caracteres."
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::Validation(
            "O nome do aluno não pode conter caracteres de controle.".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_birth_year(birth_year: Option<i32>) -> Result<()> {
    if let Some(year) = birth_year {
        if !(STUDENT_BIRTH_YEAR_MIN..=STUDENT_BIRTH_YEAR_MAX).contains(&year) {
            return Err(CoreError::Validation(format!(
                "Ano de nascimento deve estar entre {STUDENT_BIRTH_YEAR_MIN} e {STUDENT_BIRTH_YEAR_MAX}."
            )));
        }
    }
    Ok(())
}

impl CoreServices {
    pub(crate) async fn ensure_unique_active_student_name(
        &self,
        trimmed_name: &str,
        exclude_student_id: Option<&str>,
    ) -> Result<()> {
        let lower = trimmed_name.to_lowercase();
        let active_students = self.stores.students.list(false).await?;
        for existing in active_students {
            if exclude_student_id == Some(existing.id.as_str()) {
                continue;
            }
            if existing.name.to_lowercase() == lower {
                return Err(CoreError::Conflict(
                    "Já existe um aluno ativo cadastrado com esse nome.".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub async fn list_students(&self) -> Result<Vec<Student>> {
        self.stores.students.list(false).await
    }

    pub async fn create_student(&self, input: &CreateStudentInput) -> Result<Student> {
        let name = validate_student_name(&input.name)?;
        validate_birth_year(input.birth_year)?;
        self.ensure_unique_active_student_name(&name, None).await?;

        let now = format_utc_rfc3339(self.clock.now_unix_seconds());
        let student = Student {
            id: Uuid::now_v7().to_string(),
            name,
            birth_year: input.birth_year,
            active: true,
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
        };

        if let Some(tx_manager) = &self.stores.tx_manager {
            let s = student.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx_stores| {
                    let s = s.clone();
                    Box::pin(async move {
                        let created = tx_stores.students().create(&s).await?;
                        tx_stores
                            .audit()
                            .record(&CreateAuditLogInput {
                                action: "student.created".to_string(),
                                entity: "student".to_string(),
                                entity_id: Some(created.id.clone()),
                            })
                            .await?;
                        Ok(created)
                    })
                },
            )
            .await
        } else {
            let created = self.stores.students.create(&student).await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "student.created".to_string(),
                    entity: "student".to_string(),
                    entity_id: Some(created.id.clone()),
                })
                .await?;
            Ok(created)
        }
    }

    pub async fn update_student(
        &self,
        id: &str,
        name: &str,
        birth_year: Option<i32>,
    ) -> Result<Student> {
        let trimmed_id = id.trim();
        if trimmed_id.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do aluno é obrigatório.".to_string(),
            ));
        }

        let validated_name = validate_student_name(name)?;
        validate_birth_year(birth_year)?;

        let existing = self
            .stores
            .students
            .find_by_id(trimmed_id)
            .await?
            .ok_or_else(|| CoreError::NotFound("Aluno não encontrado.".to_string()))?;

        if !existing.active || existing.deleted_at.is_some() {
            return Err(CoreError::Validation(
                "O aluno informado está arquivado ou inativo.".to_string(),
            ));
        }

        self.ensure_unique_active_student_name(&validated_name, Some(trimmed_id))
            .await?;

        let now = format_utc_rfc3339(self.clock.now_unix_seconds());
        let updated_model = Student {
            id: existing.id.clone(),
            name: validated_name,
            birth_year,
            active: existing.active,
            created_at: existing.created_at,
            updated_at: now,
            deleted_at: None,
        };

        if let Some(tx_manager) = &self.stores.tx_manager {
            let s = updated_model.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx_stores| {
                    let s = s.clone();
                    Box::pin(async move {
                        let updated = tx_stores.students().update(&s).await?;
                        tx_stores
                            .audit()
                            .record(&CreateAuditLogInput {
                                action: "student.updated".to_string(),
                                entity: "student".to_string(),
                                entity_id: Some(updated.id.clone()),
                            })
                            .await?;
                        Ok(updated)
                    })
                },
            )
            .await
        } else {
            let updated = self.stores.students.update(&updated_model).await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "student.updated".to_string(),
                    entity: "student".to_string(),
                    entity_id: Some(updated.id.clone()),
                })
                .await?;
            Ok(updated)
        }
    }

    /// Arquiva um aluno via soft-delete, preservando todo o progresso e histórico.
    /// Se houver PIN dos pais configurado, exige token válido do painel.
    pub async fn archive_student(&self, id: &str) -> Result<()> {
        self.archive_student_authorized(id, None).await
    }

    /// Arquiva um aluno via soft-delete com verificação opcional do token do painel dos pais.
    /// Se for o aluno atual salvo em `setting`, limpa `current_student_id`.
    pub async fn archive_student_authorized(
        &self,
        id: &str,
        panel_token: Option<&str>,
    ) -> Result<()> {
        self.require_parent_session_if_pin_configured(panel_token)
            .await?;

        let trimmed_id = id.trim();
        if trimmed_id.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do aluno é obrigatório.".to_string(),
            ));
        }

        let existing = self
            .stores
            .students
            .find_by_id(trimmed_id)
            .await?
            .ok_or_else(|| CoreError::NotFound("Aluno não encontrado.".to_string()))?;

        if existing.deleted_at.is_some() {
            return Err(CoreError::NotFound("Aluno não encontrado.".to_string()));
        }

        let now = format_utc_rfc3339(self.clock.now_unix_seconds());
        let target_id = existing.id;

        if let Some(tx_manager) = &self.stores.tx_manager {
            let tid = target_id.clone();
            let ts = now.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx_stores| {
                    let tid = tid.clone();
                    let ts = ts.clone();
                    Box::pin(async move {
                        tx_stores.students().soft_delete(&tid, &ts).await?;
                        if let Some(current) =
                            tx_stores.settings().get(SETTING_CURRENT_STUDENT_ID).await?
                        {
                            if current.setting_value == tid {
                                tx_stores
                                    .settings()
                                    .delete(SETTING_CURRENT_STUDENT_ID)
                                    .await?;
                            }
                        }
                        tx_stores
                            .audit()
                            .record(&CreateAuditLogInput {
                                action: "student.archived".to_string(),
                                entity: "student".to_string(),
                                entity_id: Some(tid),
                            })
                            .await?;
                        Ok(())
                    })
                },
            )
            .await
        } else {
            self.stores.students.soft_delete(&target_id, &now).await?;
            if let Some(current) = self.stores.settings.get(SETTING_CURRENT_STUDENT_ID).await? {
                if current.setting_value == target_id {
                    self.stores
                        .settings
                        .delete(SETTING_CURRENT_STUDENT_ID)
                        .await?;
                }
            }
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "student.archived".to_string(),
                    entity: "student".to_string(),
                    entity_id: Some(target_id),
                })
                .await?;
            Ok(())
        }
    }

    /// Retorna o aluno atual salvo em `setting` (`current_student_id`).
    /// Se estiver arquivado ou inexistente, limpa a chave e retorna `None`.
    pub async fn get_current_student(&self) -> Result<Option<Student>> {
        let Some(setting) = self.stores.settings.get(SETTING_CURRENT_STUDENT_ID).await? else {
            return Ok(None);
        };

        let student_id = setting.setting_value.trim();
        if student_id.is_empty() {
            self.stores
                .settings
                .delete(SETTING_CURRENT_STUDENT_ID)
                .await?;
            return Ok(None);
        }

        match self.stores.students.find_by_id(student_id).await? {
            Some(student) if student.active && student.deleted_at.is_none() => Ok(Some(student)),
            _ => {
                self.stores
                    .settings
                    .delete(SETTING_CURRENT_STUDENT_ID)
                    .await?;
                Ok(None)
            }
        }
    }

    /// Define o aluno atual em `setting` (`current_student_id`), validando que está ativo.
    pub async fn set_current_student(&self, student_id: &str) -> Result<Student> {
        let trimmed = student_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do aluno é obrigatório.".to_string(),
            ));
        }

        let student = self
            .stores
            .students
            .find_by_id(trimmed)
            .await?
            .ok_or_else(|| CoreError::NotFound("Aluno não encontrado.".to_string()))?;

        if !student.active || student.deleted_at.is_some() {
            return Err(CoreError::Validation(
                "Não é possível selecionar um aluno arquivado ou inativo.".to_string(),
            ));
        }

        let now = format_utc_rfc3339(self.clock.now_unix_seconds());
        let setting = Setting {
            id: Uuid::now_v7().to_string(),
            setting_key: SETTING_CURRENT_STUDENT_ID.to_string(),
            setting_value: student.id.clone(),
            created_at: now.clone(),
            updated_at: now,
        };

        if let Some(tx_manager) = &self.stores.tx_manager {
            let s = setting.clone();
            let sid = student.id.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx_stores| {
                    let s = s.clone();
                    let sid = sid.clone();
                    Box::pin(async move {
                        tx_stores.settings().set(&s).await?;
                        tx_stores
                            .audit()
                            .record(&CreateAuditLogInput {
                                action: "student.selected".to_string(),
                                entity: "student".to_string(),
                                entity_id: Some(sid),
                            })
                            .await?;
                        Ok(())
                    })
                },
            )
            .await?;
        } else {
            self.stores.settings.set(&setting).await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action: "student.selected".to_string(),
                    entity: "student".to_string(),
                    entity_id: Some(student.id.clone()),
                })
                .await?;
        }

        Ok(student)
    }
}
