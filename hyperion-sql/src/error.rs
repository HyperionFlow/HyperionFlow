use hyperion_lang::{
    error::ASTError,
    expression::{Field, SystemField},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SQLError {
    #[error("{0}")]
    ASTError(#[from] ASTError),
    #[error("Unsupported SQL type {0}")]
    UnsupportedType(String),
    #[error("Invalid column: {0}")]
    InvalidColumn(String),
    #[error("Invalid table: {0}")]
    InvalidTable(String),
    #[error("{0}")]
    Custom(String),

    // Compile specific errors
    #[error("SQL compiler doesn't support parsing system fields ({0})")]
    InvalidSystemField(SystemField),
    #[error("SQL compiler doesn't support parsing nested fields ({0})")]
    InvalidNestedField(Field),
}
