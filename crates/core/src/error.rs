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

pub type Result<T> = std::result::Result<T, CoreError>;
