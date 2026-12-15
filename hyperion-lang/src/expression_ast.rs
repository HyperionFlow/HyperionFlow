use hyperion_value::Value;
use pest::{Parser, iterators::Pair};

use crate::{
    arena_tree::{ArenaTree, Ref},
    ast::FromPair,
    error::ASTError,
    expression::{
        Escape, Expression, Identifier, Placeholder,
        UnExpOp::{self, Exp},
        expression::FieldReference,
    },
    folder::ExpressionFolder,
    parser::{LangParser, Rule},
};

#[derive(Debug, Default, Clone)]
pub struct LogicalExpression {
    pub tree: ArenaTree<Expression>,
}

impl From<Expression> for LogicalExpression {
    fn from(value: Expression) -> Self {
        let mut logical = Self::default();

        let value_ref = logical.tree.add(value);
        logical.tree.set_root(value_ref);

        logical
    }
}

impl LogicalExpression {
    /// Parse logical expression as a query into a [`LogicalExpression`] type
    /// The expression is internally represented by an arena AST
    pub fn parse(expr: &str) -> Result<Self, ASTError> {
        let pairs = LangParser::parse(Rule::expr, expr)
            .map_err(|e| ASTError::ParsingError(format!("Expression parsing error {e}")))?;

        let pair = pairs.into_iter().next().unwrap();

        Self::parse_pair(pair)
    }

    pub fn parse_pair(pair: Pair<'_, Rule>) -> Result<Self, ASTError> {
        let mut logical_expr = Self::default();

        let root = logical_expr.build_expression(pair)?;
        logical_expr.tree.set_root(root);

        Ok(logical_expr)
    }

    /// Internal recursion function to recursively build the expression tree.
    /// The tree is build bottom up by having the top expressions recurse to the leaf nodes
    /// The leaf nodes are then build into [`Expression`], returing their tree node refernce for the parent
    fn build_expression(&mut self, expr: Pair<'_, Rule>) -> Result<Ref, ASTError> {
        let expr_ref = match expr.as_rule() {
            Rule::expr => {
                let mut inner = expr.into_inner();
                self.build_expression(inner.next().unwrap())?
            }
            Rule::escaper => {
                let escape = Expression::Escape(Escape::from_pair(expr)?);
                self.tree.add(escape)
            }
            Rule::unary_function => {
                let mut inner = expr.into_inner();

                let callable = inner.next().unwrap();
                let op = UnExpOp::from_pair(callable)?;
                let inner_expr = inner.next().unwrap();
                let inner_expr = self.build_expression(inner_expr)?;

                let unary = Expression::UnaryExpression {
                    op,
                    expr: inner_expr,
                };
                self.tree.add(unary)
            }
            Rule::PLACEHOLDER => {
                let placeholder = Expression::Placeholder(Placeholder::from_pair(expr)?);
                self.tree.add(placeholder)
            }
            Rule::IDENTIFIER => {
                let identifier = Expression::Identifier(Identifier::from_pair(expr)?);
                self.tree.add(identifier)
            }
            Rule::FIELD_REFERENCE => {
                let field_reference = Expression::FieldReference(FieldReference::from_pair(expr)?);
                self.tree.add(field_reference)
            }
            // Primitive types
            Rule::FLOAT | Rule::INTEGER | Rule::BOOL | Rule::TEXT | Rule::VALUE => {
                let literal = Expression::Literal(Value::from_pair(expr)?);
                self.tree.add(literal)
            }
            _ => {
                return Err(ASTError::UnexpectedRule {
                    expected: vec![
                        Rule::expr,
                        Rule::escaper,
                        Rule::unary_function,
                        Rule::IDENTIFIER,
                        Rule::FLOAT,
                        Rule::INTEGER,
                        Rule::BOOL,
                        Rule::TEXT,
                        Rule::VALUE,
                    ],
                    found: expr.as_rule(),
                    input: expr.as_str().to_string(),
                });
            }
        };

        Ok(expr_ref)
    }
}

impl LogicalExpression {
    /// Fold [`LogicalExpression`] using the provided `folder`
    pub fn fold<E: ExpressionFolder>(&self, folder: &mut E) -> Result<E::Output, E::Error> {
        if let Some(root) = self.tree.get_root() {
            self.fold_expression(*root, folder)
        } else {
            Err(ASTError::ParsingError(String::from("No root node set for expression tree")).into())
        }
    }

    /// Internal recurse function to recursively fold the [`LogicalExpression`] tree.
    /// The folding occurs bottom up.
    fn fold_expression<E: ExpressionFolder>(
        &self,
        index: Ref,
        folder: &mut E,
    ) -> Result<E::Output, E::Error> {
        if let Some(expr) = self.tree.get(index) {
            match expr {
                Expression::FieldReference(reference) => folder.fold_field_reference(reference),
                Expression::Literal(literal) => folder.fold_literal(literal),
                Expression::Escape(escape) => folder.fold_escape(escape),
                Expression::Identifier(target) => folder.fold_identifier(target),
                Expression::Placeholder(placeholder) => folder.fold_placeholder(placeholder),
                Expression::Nullary { op } => folder.fold_nullary_expression(op),
                Expression::UnaryExpression { op, expr: value } => {
                    let inner = self.fold_expression(*value, folder)?;
                    folder.fold_unary_expression(op, inner)
                }
                Expression::BinaryExpression {
                    op,
                    left_expr: left,
                    right_expr: right,
                } => {
                    let inner_left = self.fold_expression(*left, folder)?;
                    let inner_right = self.fold_expression(*right, folder)?;
                    folder.fold_binary_expression(op, inner_left, inner_right)
                }
            }
        } else {
            Err(ASTError::ParsingError("Index doesn't exist".to_string()).into())
        }
    }
}
