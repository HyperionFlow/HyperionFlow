use std::vec;

use pest::iterators::Pair;

use crate::{
    ast::FromPair,
    error::ASTError,
    expression::{Field, SystemField, expression::FieldReference},
    parser::Rule,
};

#[derive(Debug, Clone)]
pub struct GroupBy {
    pub fields: Vec<FieldReference>,
}

impl<'i> FromPair<'i> for GroupBy {
    fn from_pair(pair: Pair<'i, Rule>) -> Result<Self, ASTError> {
        let mut columns = Vec::new();

        for inner in pair.into_inner().into_iter() {
            let field = FieldReference::from_pair(inner)?;
            columns.push(field);
        }

        Ok(Self { fields: columns })
    }
}
