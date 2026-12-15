use std::fmt::Display;

use pest::iterators::Pair;

use crate::{ast::FromPair, error::ASTError, expression::Identifier, parser::Rule};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    fields: Vec<Identifier>,
}

impl Display for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_string())
    }
}

impl From<Identifier> for Field {
    fn from(value: Identifier) -> Self {
        Self {
            fields: vec![value],
        }
    }
}

impl From<&str> for Field {
    fn from(value: &str) -> Self {
        let mut parts = Vec::new();
        for part in value.split(".") {
            parts.push(Identifier::from(part));
        }
        Self { fields: parts }
    }
}

impl Field {
    pub fn is_nested(&self) -> bool {
        self.fields.len() > 1
    }

    pub fn as_string(&self) -> String {
        let x: Vec<&str> = self.fields.iter().map(|i| i.as_str()).collect();
        x.join(".")
    }
}

impl<'i> FromPair<'i> for Field {
    fn from_pair(pair: Pair<'i, Rule>) -> Result<Self, ASTError> {
        match pair.as_rule() {
            Rule::IDENTIFIER => Ok(Self {
                fields: vec![Identifier::from(
                    pair.into_inner().next().unwrap().to_string(),
                )],
            }),
            Rule::FIELD_REFERENCE => {
                let mut parts = Vec::new();

                for inner in pair.into_inner() {
                    let identifier = Identifier::from_pair(inner)?;
                    parts.push(identifier);
                }

                Ok(Self { fields: parts })
            }
            _ => Err(ASTError::UnexpectedRule {
                expected: vec![Rule::IDENTIFIER, Rule::FIELD_REFERENCE],
                found: pair.as_rule(),
                input: pair.to_string(),
            }),
        }
    }
}
