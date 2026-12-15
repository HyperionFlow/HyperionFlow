use pest::iterators::Pair;

use crate::ast::FromPair;
use crate::error::ASTError;
use crate::parser::Rule;

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub struct Identifier {
    pub(crate) inner: String,
}

impl Identifier {
    pub fn new(s: impl Into<String>) -> Self {
        Self { inner: s.into() }
    }

    pub fn as_str(&self) -> &str {
        self.inner.as_str()
    }

    pub fn to_string(self) -> String {
        self.inner
    }
}

impl From<&str> for Identifier {
    fn from(value: &str) -> Self {
        Self {
            inner: value.to_string(),
        }
    }
}

impl From<String> for Identifier {
    fn from(value: String) -> Self {
        Self { inner: value }
    }
}

impl<'i> FromPair<'i> for Identifier {
    fn from_pair(pair: Pair<'i, Rule>) -> Result<Self, ASTError> {
        dbg!(&pair);
        match pair.as_rule() {
            Rule::IDENTIFIER => Ok(Self {
                inner: pair.as_str().to_string(),
            }),
            _ => Err(ASTError::ParsingError(format!(
                "Error parsing pair to target"
            ))),
        }
    }
}
