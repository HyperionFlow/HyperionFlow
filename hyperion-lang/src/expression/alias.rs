use pest::iterators::Pair;

use crate::error::ASTError;
use crate::expression_ast::LogicalExpression;
use crate::parser::Rule;
use crate::{ast::FromPair, expression::identifier::Identifier};

#[derive(Debug, Clone)]
pub struct AliasExpression {
    pub expression: LogicalExpression,
    pub alias: Option<Identifier>,
}

impl<'i> FromPair<'i> for AliasExpression {
    fn from_pair(pair: Pair<'i, Rule>) -> Result<Self, ASTError> {
        let alias = match pair.as_rule() {
            Rule::IDENTIFIER => {
                let expr_ast = LogicalExpression::parse_pair(pair)?;
                AliasExpression {
                    expression: expr_ast,
                    alias: None,
                }
            }
            Rule::FIELD_REFERENCE => {
                let expr_ast = LogicalExpression::parse_pair(pair)?;
                AliasExpression {
                    expression: expr_ast,
                    alias: None,
                }
            }
            Rule::expr_alias => {
                let mut inner = pair.into_inner();
                let project_expr = inner.next().unwrap();
                let identifier = inner.next().unwrap();
                let identifier = Identifier::from_pair(identifier)?;

                let project_expr = LogicalExpression::parse_pair(project_expr)?;

                AliasExpression {
                    expression: project_expr,
                    alias: Some(identifier),
                }
            }
            _ => {
                return Err(ASTError::UnexpectedRule {
                    expected: vec![Rule::IDENTIFIER, Rule::expr_alias],
                    found: pair.as_rule(),
                    input: pair.as_str().to_string(),
                });
            }
        };

        Ok(alias)
    }
}
