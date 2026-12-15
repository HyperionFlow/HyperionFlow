use hyperion_value::{Value, ValueType};
use serde::{Deserialize, Serialize};

use crate::error::SQLError;

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq, Clone)]
#[serde(rename_all = "snake_case")]
pub enum SQLValueType {
    Null,
    Bool,
    Text,
    Integer,
    Float,
    Bytes,
    Timestamp,
}

impl TryFrom<ValueType> for SQLValueType {
    type Error = SQLError;

    fn try_from(value: ValueType) -> Result<Self, Self::Error> {
        match value {
            ValueType::Null => Ok(SQLValueType::Null),
            ValueType::Boolean => Ok(SQLValueType::Bool),
            ValueType::Bytes => Ok(SQLValueType::Bytes),
            ValueType::Integer => Ok(SQLValueType::Integer),
            ValueType::Float => Ok(SQLValueType::Float),
            ValueType::String => Ok(SQLValueType::Text),
            ValueType::Timestamp => Ok(SQLValueType::Timestamp),
            _ => Err(SQLError::UnsupportedType(format!("{value}"))),
        }
    }
}

#[derive(Debug)]
pub struct SQLValue(pub Value);

impl From<Value> for SQLValue {
    fn from(value: Value) -> Self {
        SQLValue(value)
    }
}
