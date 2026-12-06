use crate::domain::{
    CreateAuditLogInput, PanelStatus, PanelUnlockResult, PinResetResult, PinSetupResult, Setting,
};
use crate::error::{CoreError, Result};
use crate::services::clock::{format_utc_rfc3339, parse_rfc3339_unix};
use crate::services::CoreServices;
use crate::store::{run_in_tx, TransactionPolicy};
use argon2::password_hash::{
    Error as PasswordHashError, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::{Algorithm, Argon2, Params, Version};
use std::collections::HashMap;
use uuid::Uuid;

pub const SETTING_PARENT_PIN_HASH: &str = "parent_pin_hash";
pub const SETTING_PARENT_RECOVERY_HASH: &str = "parent_recovery_hash";
pub const SETTING_PARENT_PIN_FAILURES: &str = "parent_pin_failures";
pub const SETTING_PARENT_PIN_LOCKED_UNTIL: &str = "parent_pin_locked_until";
pub const SETTING_STUDENT_PACE_PREFIX: &str = "student_pace_percent:";

pub fn student_pace_setting_key(student_id: &str) -> String {
    format!("{SETTING_STUDENT_PACE_PREFIX}{student_id}")
}

pub const PARENT_SESSION_IDLE_TIMEOUT_SECONDS: u64 = 600;
pub const PIN_MIN_DIGITS: usize = 4;
pub const PIN_MAX_DIGITS: usize = 6;
pub const RECOVERY_CODE_LENGTH: usize = 12;
pub const RECOVERY_ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

pub const ARGON2_PROD_M_COST_KIB: u32 = 19_456;
pub const ARGON2_PROD_T_COST: u32 = 2;
pub const ARGON2_PROD_P_COST: u32 = 1;
const ARGON2_OUTPUT_LEN: usize = 32;

/// Abstração de derivação/verificação de PIN e código de recuperação (permite parâmetros
/// reduzidos e hasher contador apenas em testes automatizados).
pub trait PinHasher: Send + Sync {
    fn hash(&self, secret: &str) -> Result<String>;
    fn verify(&self, secret: &str, phc: &str) -> Result<bool>;
}

/// Implementação Argon2id oficial (RustCrypto) com sal de 16 bytes via OS RNG (`getrandom`).
#[derive(Debug, Clone)]
pub struct Argon2PinHasher {
    m_cost: u32,
    t_cost: u32,
    p_cost: u32,
}

impl Argon2PinHasher {
    pub const fn production() -> Self {
        Self {
            m_cost: ARGON2_PROD_M_COST_KIB,
            t_cost: ARGON2_PROD_T_COST,
            p_cost: ARGON2_PROD_P_COST,
        }
    }

    pub const fn with_params(m_cost: u32, t_cost: u32, p_cost: u32) -> Self {
        Self {
            m_cost,
            t_cost,
            p_cost,
        }
    }

    fn build_argon2(&self) -> Result<Argon2<'static>> {
        let params = Params::new(
            self.m_cost,
            self.t_cost,
            self.p_cost,
            Some(ARGON2_OUTPUT_LEN),
        )
        .map_err(|_| CoreError::Internal("Parâmetros Argon2id inválidos.".to_string()))?;
        Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
    }
}

impl Default for Argon2PinHasher {
    fn default() -> Self {
        Self::production()
    }
}

impl PinHasher for Argon2PinHasher {
    fn hash(&self, secret: &str) -> Result<String> {
        let mut salt_bytes = [0_u8; 16];
        getrandom::getrandom(&mut salt_bytes)
            .map_err(|_| CoreError::Internal("Falha ao obter entropia do sistema.".to_string()))?;
        let salt = SaltString::encode_b64(&salt_bytes).map_err(|_| {
            CoreError::Internal("Falha ao codificar sal criptográfico.".to_string())
        })?;
        let argon2 = self.build_argon2()?;
        let hash = argon2
            .hash_password(secret.as_bytes(), &salt)
            .map_err(|_| CoreError::Internal("Falha ao calcular hash de segurança.".to_string()))?;
        Ok(hash.to_string())
    }

    fn verify(&self, secret: &str, phc: &str) -> Result<bool> {
        let parsed = PasswordHash::new(phc).map_err(|_| {
            CoreError::Internal("Hash de segurança persistido inválido.".to_string())
        })?;
        let argon2 = self.build_argon2()?;
        match argon2.verify_password(secret.as_bytes(), &parsed) {
            Ok(()) => Ok(true),
            Err(PasswordHashError::Password) => Ok(false),
            Err(_) => Err(CoreError::Internal(
                "Falha ao verificar credencial de segurança.".to_string(),
            )),
        }
    }
}

/// Sessão ativa do Painel dos Pais em memória (1 sessão por vez, expira em 10 min de inatividade).
#[derive(Default)]
pub(crate) struct PendingPanelSessions {
    sessions: HashMap<String, i64>,
}

impl PendingPanelSessions {
    pub(crate) fn replace_with(&mut self, token: String, now_unix: i64) {
        self.sessions.clear();
        self.sessions.insert(token, now_unix);
    }

    pub(crate) fn clear(&mut self) {
        self.sessions.clear();
    }

    pub(crate) fn remove(&mut self, token: &str) {
        self.sessions.remove(token);
    }

    pub(crate) fn validate_and_touch(&mut self, token: &str, now_unix: i64) -> bool {
        let Some(last_activity) = self.sessions.get(token).copied() else {
            return false;
        };
        let elapsed = now_unix.saturating_sub(last_activity);
        if elapsed >= i64::try_from(PARENT_SESSION_IDLE_TIMEOUT_SECONDS).unwrap_or(600) {
            self.sessions.remove(token);
            return false;
        }
        self.sessions.insert(token.to_string(), now_unix);
        true
    }
}

pub fn validate_pin(pin: &str) -> Result<()> {
    let len = pin.len();
    if !(PIN_MIN_DIGITS..=PIN_MAX_DIGITS).contains(&len) || !pin.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(CoreError::Validation(
            "O PIN deve conter entre 4 e 6 dígitos numéricos.".to_string(),
        ));
    }
    Ok(())
}

pub fn normalize_recovery_code(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

pub fn generate_recovery_code() -> Result<String> {
    let mut bytes = [0_u8; RECOVERY_CODE_LENGTH];
    getrandom::getrandom(&mut bytes)
        .map_err(|_| CoreError::Internal("Falha ao obter entropia do sistema.".to_string()))?;
    // 32 símbolos dividem 256 exatamente (8 cada) => zero viés com máscara 0x1F.
    // Exibido em grupos XXXX-XXXX-XXXX para leitura e anotação em papel.
    let mut code = String::with_capacity(RECOVERY_CODE_LENGTH + 2);
    for (idx_pos, b) in bytes.into_iter().enumerate() {
        if idx_pos == 4 || idx_pos == 8 {
            code.push('-');
        }
        let idx = usize::from(b & 0x1F);
        code.push(char::from(RECOVERY_ALPHABET[idx]));
    }
    Ok(code)
}

fn generate_session_token() -> Result<String> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut bytes = [0_u8; 32];
    getrandom::getrandom(&mut bytes)
        .map_err(|_| CoreError::Internal("Falha ao gerar token de sessão.".to_string()))?;
    let mut out = String::with_capacity(64);
    for b in bytes {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0F)]));
    }
    Ok(out)
}

pub fn lockout_duration_and_level(failures: u32) -> Option<(u64, &'static str)> {
    match failures {
        0..=4 => None,
        5 => Some((60, "level_1_60s")),
        6 => Some((300, "level_2_300s")),
        7 => Some((900, "level_3_900s")),
        _ => Some((3600, "level_4_3600s")),
    }
}

fn make_setting(key: &str, value: &str, now: &str) -> Setting {
    Setting {
        id: Uuid::now_v7().to_string(),
        setting_key: key.to_string(),
        setting_value: value.to_string(),
        created_at: now.to_string(),
        updated_at: now.to_string(),
    }
}

impl CoreServices {
    pub(crate) fn validate_and_touch_panel_token(&self, token: &str) -> Result<()> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err(CoreError::parent_session_expired());
        }
        let now_unix = self.clock.now_unix_seconds();
        let mut guard = self
            .panel_sessions
            .lock()
            .map_err(|_| CoreError::Internal("Falha ao verificar sessão do painel.".to_string()))?;
        if guard.validate_and_touch(trimmed, now_unix) {
            Ok(())
        } else {
            Err(CoreError::parent_session_expired())
        }
    }

    async fn active_lockout_remaining_seconds(&self) -> Result<u64> {
        let Some(setting) = self
            .stores
            .settings
            .get(SETTING_PARENT_PIN_LOCKED_UNTIL)
            .await?
        else {
            return Ok(0);
        };
        let raw = setting.setting_value.trim();
        if raw.is_empty() {
            return Ok(0);
        }
        let Ok(locked_until_unix) = parse_rfc3339_unix(raw) else {
            return Ok(0);
        };
        let now_unix = self.clock.now_unix_seconds();
        if locked_until_unix > now_unix {
            Ok(u64::try_from(locked_until_unix - now_unix).unwrap_or(0))
        } else {
            Ok(0)
        }
    }

    async fn read_pin_failures(&self) -> Result<u32> {
        let Some(setting) = self
            .stores
            .settings
            .get(SETTING_PARENT_PIN_FAILURES)
            .await?
        else {
            return Ok(0);
        };
        Ok(setting.setting_value.trim().parse::<u32>().unwrap_or(0))
    }

    async fn record_auth_failure(&self, wrong_secret_message: &str) -> Result<CoreError> {
        let now_unix = self.clock.now_unix_seconds();
        let now_iso = format_utc_rfc3339(now_unix);
        let new_failures = self.read_pin_failures().await?.saturating_add(1);

        let lockout = lockout_duration_and_level(new_failures);
        let locked_until_value = match lockout {
            Some((secs, _)) => {
                format_utc_rfc3339(now_unix.saturating_add(i64::try_from(secs).unwrap_or(3600)))
            }
            None => String::new(),
        };

        let s_fail = make_setting(
            SETTING_PARENT_PIN_FAILURES,
            &new_failures.to_string(),
            &now_iso,
        );
        let s_lock = make_setting(
            SETTING_PARENT_PIN_LOCKED_UNTIL,
            &locked_until_value,
            &now_iso,
        );
        let audit_level = lockout.map(|(_, lvl)| lvl.to_string());

        if let Some(tx_manager) = &self.stores.tx_manager {
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let s_fail = s_fail.clone();
                    let s_lock = s_lock.clone();
                    let audit_level = audit_level.clone();
                    Box::pin(async move {
                        tx.settings().set(&s_fail).await?;
                        tx.settings().set(&s_lock).await?;
                        if let Some(level) = audit_level {
                            tx.audit()
                                .record(&CreateAuditLogInput {
                                    action: "panel_locked_out".to_string(),
                                    entity: "parent_panel".to_string(),
                                    entity_id: Some(level),
                                })
                                .await?;
                        }
                        Ok(())
                    })
                },
            )
            .await?;
        } else {
            self.stores.settings.set(&s_fail).await?;
            self.stores.settings.set(&s_lock).await?;
            if let Some(level) = audit_level {
                self.stores
                    .audit
                    .record(&CreateAuditLogInput {
                        action: "panel_locked_out".to_string(),
                        entity: "parent_panel".to_string(),
                        entity_id: Some(level),
                    })
                    .await?;
            }
        }

        if let Some((secs, _)) = lockout {
            Ok(CoreError::parent_panel_locked(secs))
        } else {
            Ok(CoreError::Validation(wrong_secret_message.to_string()))
        }
    }

    async fn reset_auth_failures(&self, now_iso: &str) -> Result<()> {
        let s_fail = make_setting(SETTING_PARENT_PIN_FAILURES, "0", now_iso);
        let s_lock = make_setting(SETTING_PARENT_PIN_LOCKED_UNTIL, "", now_iso);
        if let Some(tx_manager) = &self.stores.tx_manager {
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let s_fail = s_fail.clone();
                    let s_lock = s_lock.clone();
                    Box::pin(async move {
                        tx.settings().set(&s_fail).await?;
                        tx.settings().set(&s_lock).await?;
                        Ok(())
                    })
                },
            )
            .await
        } else {
            self.stores.settings.set(&s_fail).await?;
            self.stores.settings.set(&s_lock).await?;
            Ok(())
        }
    }

    async fn persist_pin_credentials(
        &self,
        pin_hash: &str,
        recovery_hash: &str,
        audit_action: &str,
        now_iso: &str,
    ) -> Result<()> {
        let s_pin = make_setting(SETTING_PARENT_PIN_HASH, pin_hash, now_iso);
        let s_rec = make_setting(SETTING_PARENT_RECOVERY_HASH, recovery_hash, now_iso);
        let s_fail = make_setting(SETTING_PARENT_PIN_FAILURES, "0", now_iso);
        let s_lock = make_setting(SETTING_PARENT_PIN_LOCKED_UNTIL, "", now_iso);
        let action = audit_action.to_string();

        if let Some(tx_manager) = &self.stores.tx_manager {
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let s_pin = s_pin.clone();
                    let s_rec = s_rec.clone();
                    let s_fail = s_fail.clone();
                    let s_lock = s_lock.clone();
                    let action = action.clone();
                    Box::pin(async move {
                        tx.settings().set(&s_pin).await?;
                        tx.settings().set(&s_rec).await?;
                        tx.settings().set(&s_fail).await?;
                        tx.settings().set(&s_lock).await?;
                        tx.audit()
                            .record(&CreateAuditLogInput {
                                action,
                                entity: "parent_panel".to_string(),
                                entity_id: None,
                            })
                            .await?;
                        Ok(())
                    })
                },
            )
            .await
        } else {
            self.stores.settings.set(&s_pin).await?;
            self.stores.settings.set(&s_rec).await?;
            self.stores.settings.set(&s_fail).await?;
            self.stores.settings.set(&s_lock).await?;
            self.stores
                .audit
                .record(&CreateAuditLogInput {
                    action,
                    entity: "parent_panel".to_string(),
                    entity_id: None,
                })
                .await?;
            Ok(())
        }
    }

    pub async fn get_panel_status(&self) -> Result<PanelStatus> {
        let pin_configured = self
            .stores
            .settings
            .get(SETTING_PARENT_PIN_HASH)
            .await?
            .is_some_and(|s| !s.setting_value.trim().is_empty());
        let locked_until_seconds_remaining = self.active_lockout_remaining_seconds().await?;
        Ok(PanelStatus {
            pin_configured,
            locked_until_seconds_remaining,
        })
    }

    pub async fn setup_parent_pin(&self, pin: &str, pin_confirm: &str) -> Result<PinSetupResult> {
        if self
            .stores
            .settings
            .get(SETTING_PARENT_PIN_HASH)
            .await?
            .is_some_and(|s| !s.setting_value.trim().is_empty())
        {
            return Err(CoreError::Conflict(
                "O PIN do Painel dos Pais já está configurado.".to_string(),
            ));
        }

        validate_pin(pin)?;
        if pin != pin_confirm {
            return Err(CoreError::Validation(
                "Os dois campos de PIN não conferem.".to_string(),
            ));
        }

        let recovery_code = generate_recovery_code()?;
        let pin_hash = self.pin_hasher.hash(pin)?;
        let recovery_hash = self
            .pin_hasher
            .hash(&normalize_recovery_code(&recovery_code))?;
        let now_iso = format_utc_rfc3339(self.clock.now_unix_seconds());

        self.persist_pin_credentials(&pin_hash, &recovery_hash, "pin_created", &now_iso)
            .await?;

        Ok(PinSetupResult { recovery_code })
    }

    pub async fn unlock_parent_panel(&self, pin: &str) -> Result<PanelUnlockResult> {
        let Some(pin_setting) = self.stores.settings.get(SETTING_PARENT_PIN_HASH).await? else {
            return Err(CoreError::Validation(
                "O PIN do Painel dos Pais ainda não foi configurado.".to_string(),
            ));
        };
        let pin_hash = pin_setting.setting_value.trim();
        if pin_hash.is_empty() {
            return Err(CoreError::Validation(
                "O PIN do Painel dos Pais ainda não foi configurado.".to_string(),
            ));
        }

        // Durante bloqueio ativo, verify NÃO é executado.
        let remaining = self.active_lockout_remaining_seconds().await?;
        if remaining > 0 {
            return Err(CoreError::parent_panel_locked(remaining));
        }

        validate_pin(pin)?;

        let matched = self.pin_hasher.verify(pin, pin_hash)?;
        if !matched {
            let err = self
                .record_auth_failure("PIN incorreto. Tente de novo.")
                .await?;
            return Err(err);
        }

        let now_unix = self.clock.now_unix_seconds();
        let now_iso = format_utc_rfc3339(now_unix);
        self.reset_auth_failures(&now_iso).await?;

        let token = generate_session_token()?;
        {
            let mut guard = self.panel_sessions.lock().map_err(|_| {
                CoreError::Internal("Falha ao registrar sessão do painel.".to_string())
            })?;
            guard.replace_with(token.clone(), now_unix);
        }

        Ok(PanelUnlockResult {
            token,
            idle_timeout_seconds: PARENT_SESSION_IDLE_TIMEOUT_SECONDS,
        })
    }

    pub async fn lock_parent_panel(&self, token: &str) -> Result<()> {
        let mut guard = self
            .panel_sessions
            .lock()
            .map_err(|_| CoreError::Internal("Falha ao encerrar sessão do painel.".to_string()))?;
        guard.remove(token.trim());
        Ok(())
    }

    pub async fn change_parent_pin(
        &self,
        token: &str,
        current_pin: &str,
        new_pin: &str,
    ) -> Result<PinSetupResult> {
        self.validate_and_touch_panel_token(token)?;

        let Some(pin_setting) = self.stores.settings.get(SETTING_PARENT_PIN_HASH).await? else {
            return Err(CoreError::Validation(
                "O PIN do Painel dos Pais ainda não foi configurado.".to_string(),
            ));
        };
        let pin_hash = pin_setting.setting_value.trim();

        let remaining = self.active_lockout_remaining_seconds().await?;
        if remaining > 0 {
            return Err(CoreError::parent_panel_locked(remaining));
        }

        validate_pin(current_pin)?;
        validate_pin(new_pin)?;

        let matched = self.pin_hasher.verify(current_pin, pin_hash)?;
        if !matched {
            let err = self
                .record_auth_failure("PIN atual incorreto. Tente de novo.")
                .await?;
            return Err(err);
        }

        let recovery_code = generate_recovery_code()?;
        let new_pin_hash = self.pin_hasher.hash(new_pin)?;
        let new_recovery_hash = self
            .pin_hasher
            .hash(&normalize_recovery_code(&recovery_code))?;
        let now_iso = format_utc_rfc3339(self.clock.now_unix_seconds());

        self.persist_pin_credentials(&new_pin_hash, &new_recovery_hash, "pin_changed", &now_iso)
            .await?;

        // Invalidar sessão atual ao alterar o PIN.
        if let Ok(mut guard) = self.panel_sessions.lock() {
            guard.clear();
        }

        Ok(PinSetupResult { recovery_code })
    }

    pub async fn reset_parent_pin(
        &self,
        recovery_code: &str,
        new_pin: &str,
    ) -> Result<PinResetResult> {
        let Some(rec_setting) = self
            .stores
            .settings
            .get(SETTING_PARENT_RECOVERY_HASH)
            .await?
        else {
            return Err(CoreError::Validation(
                "Nenhum código de recuperação configurado.".to_string(),
            ));
        };
        let rec_hash = rec_setting.setting_value.trim();
        if rec_hash.is_empty() {
            return Err(CoreError::Validation(
                "Nenhum código de recuperação configurado.".to_string(),
            ));
        }

        let remaining = self.active_lockout_remaining_seconds().await?;
        if remaining > 0 {
            return Err(CoreError::parent_panel_locked(remaining));
        }

        validate_pin(new_pin)?;
        let normalized = normalize_recovery_code(recovery_code);
        if normalized.is_empty() {
            let err = self
                .record_auth_failure("Código de recuperação incorreto.")
                .await?;
            return Err(err);
        }

        let matched = self.pin_hasher.verify(&normalized, rec_hash)?;
        if !matched {
            let err = self
                .record_auth_failure("Código de recuperação incorreto.")
                .await?;
            return Err(err);
        }

        let new_recovery_code = generate_recovery_code()?;
        let new_pin_hash = self.pin_hasher.hash(new_pin)?;
        let new_recovery_hash = self
            .pin_hasher
            .hash(&normalize_recovery_code(&new_recovery_code))?;
        let now_unix = self.clock.now_unix_seconds();
        let now_iso = format_utc_rfc3339(now_unix);

        self.persist_pin_credentials(&new_pin_hash, &new_recovery_hash, "pin_reset", &now_iso)
            .await?;

        let token = generate_session_token()?;
        {
            let mut guard = self.panel_sessions.lock().map_err(|_| {
                CoreError::Internal("Falha ao registrar sessão do painel.".to_string())
            })?;
            guard.replace_with(token.clone(), now_unix);
        }

        Ok(PinResetResult {
            recovery_code: new_recovery_code,
            token,
            idle_timeout_seconds: PARENT_SESSION_IDLE_TIMEOUT_SECONDS,
        })
    }

    /// Exige sessão válida do Painel dos Pais somente quando há um PIN configurado.
    /// Sem PIN configurado, libera a operação mantendo o comportamento anterior.
    pub async fn require_parent_session_if_pin_configured(
        &self,
        panel_token: Option<&str>,
    ) -> Result<()> {
        let pin_configured = self
            .stores
            .settings
            .get(SETTING_PARENT_PIN_HASH)
            .await?
            .is_some_and(|s| !s.setting_value.trim().is_empty());

        if !pin_configured {
            return Ok(());
        }

        let Some(raw) = panel_token else {
            return Err(CoreError::parent_session_required());
        };
        if raw.trim().is_empty() {
            return Err(CoreError::parent_session_required());
        }

        self.validate_and_touch_panel_token(raw)
    }

    /// Lê o ritmo de tempo do aluno (`100`, `125`, `150` ou `200`; padrão `100` se ausente).
    pub(crate) async fn get_student_pace_internal(&self, student_id: &str) -> Result<u32> {
        let key = student_pace_setting_key(student_id);
        let Some(setting) = self.stores.settings.get(&key).await? else {
            return Ok(crate::levels::DEFAULT_PACE_PERCENT);
        };
        let parsed = setting.setting_value.trim().parse::<u32>().map_err(|_| {
            CoreError::Validation(format!(
                "Ritmo de tempo inválido salvo para o aluno: '{}'.",
                setting.setting_value
            ))
        })?;
        crate::levels::validate_pace_percent(parsed)
    }

    pub(crate) async fn ensure_student_exists_for_panel(&self, student_id: &str) -> Result<String> {
        let trimmed = student_id.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Validation(
                "Identificador do aluno é obrigatório.".to_string(),
            ));
        }
        if let Some(reports) = &self.stores.reports {
            reports
                .find_student_including_archived(trimmed)
                .await?
                .ok_or_else(|| CoreError::NotFound("Aluno não encontrado.".to_string()))?;
        } else {
            self.stores
                .students
                .find_by_id(trimmed)
                .await?
                .ok_or_else(|| CoreError::NotFound("Aluno não encontrado.".to_string()))?;
        }
        Ok(trimmed.to_string())
    }

    /// Consulta o ritmo de tempo configurado para o aluno (exige token do painel).
    pub async fn get_student_pace(&self, token: &str, student_id: &str) -> Result<u32> {
        self.validate_and_touch_panel_token(token)?;
        let sid = self.ensure_student_exists_for_panel(student_id).await?;
        self.get_student_pace_internal(&sid).await
    }

    /// Define o ritmo de tempo do aluno em `{100, 125, 150, 200}` (exige token do painel).
    pub async fn set_student_pace(
        &self,
        token: &str,
        student_id: &str,
        percent: u32,
    ) -> Result<u32> {
        self.validate_and_touch_panel_token(token)?;
        let sid = self.ensure_student_exists_for_panel(student_id).await?;
        let valid = crate::levels::validate_pace_percent(percent)?;
        let now_iso = format_utc_rfc3339(self.clock.now_unix_seconds());
        let setting = make_setting(
            &student_pace_setting_key(&sid),
            &valid.to_string(),
            &now_iso,
        );

        if let Some(tx_manager) = &self.stores.tx_manager {
            let sid_clone = sid.clone();
            run_in_tx(
                tx_manager.as_ref(),
                &TransactionPolicy::default(),
                move |tx| {
                    let setting = setting.clone();
                    let sid_clone = sid_clone.clone();
                    Box::pin(async move {
                        tx.settings().set(&setting).await?;
                        tx.audit()
                            .record(&CreateAuditLogInput {
                                action: "student.pace_updated".to_string(),
                                entity: "student".to_string(),
                                entity_id: Some(sid_clone),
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
                    action: "student.pace_updated".to_string(),
                    entity: "student".to_string(),
                    entity_id: Some(sid),
                })
                .await?;
        }

        Ok(valid)
    }
}
