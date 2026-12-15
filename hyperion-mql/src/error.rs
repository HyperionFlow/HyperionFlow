use hyperion_core::components::store::error::StoreError;
use hyperion_lang::{error::ASTError, expression::SystemField};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MQLError {
    #[error("{0}")]
    ASTError(#[from] ASTError),
    #[error("{0}")]
    Custom(String),

    // Compiler specific errors
    #[error("MQL compiler doesn't support parsing system field ({0})")]
    InvalidSystemField(SystemField),
}

#[derive(Debug, Error)]
pub enum MongoDBError {
    #[error("{0}")]
    MQLError(#[from] MQLError),
    #[error("{0}")]
    AggregateError(String),
    #[error("{0}")]
    InsertError(String),
    #[error("{0}")]
    ConnectionError(String),
    #[error("{0}")]
    ReadError(String),
}

impl Into<StoreError> for MongoDBError {
    fn into(self) -> StoreError {
        match self {
            MongoDBError::MQLError(error) => StoreError::Custom(error.to_string()),
            MongoDBError::AggregateError(error) => StoreError::Custom(error),
            MongoDBError::ConnectionError(error) => StoreError::ConnectionError(error),
            MongoDBError::InsertError(error) => StoreError::WriteError(error),
            MongoDBError::ReadError(error) => StoreError::ReadError(error),
        }
    }
}
