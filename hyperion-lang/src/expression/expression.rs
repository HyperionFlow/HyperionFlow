use std::fmt::Display;

use hyperion_value::Value;
use pest::{iterators::Pair, pratt_parser::Op};

use crate::{
    arena_tree::Ref,
    ast::FromPair,
    error::ASTError,
    expression::{
        BinExpOp, Escape, Field, Identifier, NullExpOp, Placeholder, SystemField, UnExpOp,
    },
    parser::Rule,
};

#[derive(Debug, Clone)]
pub enum FieldReference {
    Field(Field),
    SystemField(SystemField),
}

impl FieldReference {
    pub fn is_field(&self) -> bool {
        matches!(self, FieldReference::Field(_))
    }

    pub fn is_system_field(&self) -> bool {
        matches!(self, FieldReference::SystemField(_))
    }
}

impl<'i> FromPair<'i> for FieldReference {
    fn from_pair(pair: Pair<'i, Rule>) -> Result<Self, ASTError> {
        dbg!(&pair);
        match pair.as_rule() {
            Rule::IDENTIFIER | Rule::FIELD_REFERENCE => {
                Ok(FieldReference::Field(Field::from_pair(pair)?))
            }
            Rule::WINDOW_KEYWORD => Ok(FieldReference::SystemField(SystemField::Window)),
            Rule::KEY_KEYWORD => Ok(FieldReference::SystemField(SystemField::Key)),
            Rule::PROCESSING_TIME_KEYWORD => {
                Ok(FieldReference::SystemField(SystemField::ProcessingTime))
            }
            Rule::INGESTION_TIME_KEYWORD => {
                Ok(FieldReference::SystemField(SystemField::IngestionTime))
            }
            _ => Err(ASTError::UnexpectedRule {
                expected: vec![
                    Rule::IDENTIFIER,
                    Rule::WINDOW_KEYWORD,
                    Rule::KEY_KEYWORD,
                    Rule::PROCESSING_TIME_KEYWORD,
                    Rule::INGESTION_TIME_KEYWORD,
                ],
                found: pair.as_rule(),
                input: pair.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Expression {
    // Leaf node expressions
    /// Escape expression
    /// Defines an expression where the query parsing is escaped and a raw query is defined
    Escape(Escape),
    /// Literal expression
    /// Defines a literal value, i.e. a string or integer etc.
    Literal(Value),
    /// Identifier expression
    /// Defines a identifier, i.e., a column or table etc.
    Identifier(Identifier),
    /// Field reference expression
    /// Defines a reference to a field, similair to an identifier with nested support and built in fields
    FieldReference(FieldReference),
    /// Placeholder expression
    Placeholder(Placeholder),

    /// Nulary expression
    Nullary { op: NullExpOp },

    /// Unary expression
    /// Represents the expression:
    /// A
    /// |
    /// B
    UnaryExpression { op: UnExpOp, expr: Ref },
    /// Binary expression
    /// Represents the expression:
    ///  A
    /// / \
    /// B  C
    BinaryExpression {
        op: BinExpOp,
        left_expr: Ref,
        right_expr: Ref,
    },
}

impl Expression {
    pub fn get_type(&self) -> ExpressionType {
        match self {
            Expression::FieldReference(_) => ExpressionType::FieldReference,
            Expression::Escape(_) => ExpressionType::Escape,
            Expression::Literal(_) => ExpressionType::Literal,
            Expression::Identifier(_) => ExpressionType::Target,
            Expression::Placeholder(_) => ExpressionType::Placeholder,
            Expression::Nullary { op: _ } => ExpressionType::NullaryExpression,
            Expression::UnaryExpression { op: _, expr: _ } => ExpressionType::UnaryExpression,
            Expression::BinaryExpression {
                op: _,
                left_expr: _,
                right_expr: _,
            } => ExpressionType::BinaryExpression,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ExpressionType {
    FieldReference,
    Escape,
    Literal,
    Target,
    Placeholder,
    NullaryExpression,
    UnaryExpression,
    BinaryExpression,
}

impl Display for ExpressionType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            ExpressionType::FieldReference => "FIELD_REFERENCE",
            ExpressionType::Escape => "ESCAPE",
            ExpressionType::Literal => "LITERAL",
            ExpressionType::Target => "TARGET",
            ExpressionType::Placeholder => "PLACEHOLDER",
            ExpressionType::NullaryExpression => "NULLARY",
            ExpressionType::UnaryExpression => "UNARY",
            ExpressionType::BinaryExpression => "BINARY",
        };

        write!(f, "{s}")
    }
}
