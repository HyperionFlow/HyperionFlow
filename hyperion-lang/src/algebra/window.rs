use hyperion_value::Integer;
use pest::iterators::Pair;

use crate::{
    ast::FromPair,
    error::ASTError,
    expression::{expression::FieldReference, identifier::Identifier},
    parser::Rule,
};

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum TimeUnit {
    Seconds,
    Minutes,
    Hours,
}

impl<'i> FromPair<'i> for TimeUnit {
    fn from_pair(pair: Pair<'i, Rule>) -> Result<Self, ASTError> {
        match pair.as_str() {
            "SECONDS" => Ok(TimeUnit::Seconds),
            "MINUTES" => Ok(TimeUnit::Minutes),
            "HOURS" => Ok(TimeUnit::Hours),
            _ => Err(ASTError::UnexpectedRuleValue {
                rule: Rule::TIME_UNIT,
                value: pair.as_str().to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Window {
    /// `column`: Target time column to define select events
    /// Not set by the lang, responsiblity of the caller to set
    ///
    /// `size`: Number of events per window
    CountWindow {
        column: Option<FieldReference>,
        size: Integer,
    },
    /// `column`: Target time column
    ///
    /// `size`: Time interval size of window in seconds
    TumbleWindow {
        column: Option<FieldReference>,
        size: Integer,
        unit: TimeUnit,
    },
}
