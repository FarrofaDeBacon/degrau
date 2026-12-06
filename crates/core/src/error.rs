use crate::domain::BackupValidationReason;
use crate::engine::Track;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Erro de validação: {0}")]
    Validation(String),

    #[error("Registro não encontrado: {0}")]
    NotFound(String),

    #[error("Conflito de registro: {0}")]
    Conflict(String),

    #[error("Conflito temporário de acesso concorrente: {0}")]
    TransientConflict(String),

    #[error("Erro de banco de dados: {0}")]
    Database(String),

    #[error("Erro ao aplicar migração do banco de dados: {0}")]
    Migration(String),

    #[error("Erro interno: {0}")]
    Internal(String),
}

impl CoreError {
    pub fn backup_validation(reason: BackupValidationReason) -> Self {
        Self::Validation(format!(
            "[backup:{}] {}",
            reason.as_str(),
            reason.default_message()
        ))
    }

    pub fn backup_validation_reason(&self) -> Option<BackupValidationReason> {
        let Self::Validation(msg) = self else {
            return None;
        };
        let rest = msg.strip_prefix("[backup:")?;
        let end = rest.find(']')?;
        rest[..end].parse().ok()
    }

    pub fn parent_session_required() -> Self {
        Self::Validation(
            "[panel:parent_session_required] Digite o PIN do Painel dos Pais para continuar."
                .to_string(),
        )
    }

    pub fn is_parent_session_required(&self) -> bool {
        matches!(self, Self::Validation(msg) if msg.starts_with("[panel:parent_session_required]"))
    }

    pub fn parent_session_expired() -> Self {
        Self::Validation(
            "[panel:parent_session_expired] Sessão do Painel dos Pais expirada. Digite o PIN novamente."
                .to_string(),
        )
    }

    pub fn is_parent_session_expired(&self) -> bool {
        matches!(self, Self::Validation(msg) if msg.starts_with("[panel:parent_session_expired]"))
    }

    pub fn parent_panel_locked(remaining_seconds: u64) -> Self {
        Self::Validation(format!(
            "[panel:locked:{remaining_seconds}] Muitas tentativas incorretas. Tente novamente em {remaining_seconds} segundos."
        ))
    }

    pub fn parent_locked_seconds(&self) -> Option<u64> {
        let Self::Validation(msg) = self else {
            return None;
        };
        let rest = msg.strip_prefix("[panel:locked:")?;
        let end = rest.find(']')?;
        rest[..end].parse().ok()
    }

    pub fn track_locked(track: Track) -> Self {
        Self::Validation(format!(
            "[track:locked:{}] Esta trilha ainda está bloqueada pelos pré-requisitos.",
            track.as_str()
        ))
    }

    pub fn is_track_locked(&self) -> bool {
        matches!(self, Self::Validation(msg) if msg.starts_with("[track:locked:"))
    }

    pub fn track_locked_id(&self) -> Option<Track> {
        let Self::Validation(msg) = self else {
            return None;
        };
        let rest = msg.strip_prefix("[track:locked:")?;
        let end = rest.find(']')?;
        rest[..end].parse().ok()
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;
