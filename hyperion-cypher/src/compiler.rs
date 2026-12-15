use hyperion_lang::{
    algebra::{Filter, Print, Project, Scan, Window},
    expression::{BinExpOp, Escape, Identifier, UnExpOp, escape::StoreIdentifier},
    folder::{AlgebraFolder, ExpressionFolder},
};
use hyperion_value::Value;
use neo4rs::Query;

use crate::value::CypherError;

pub struct CypherQuery {
    pub project: Vec<CypherProject>,
    pub filter: Option<CypherExpression>,
}

impl CypherQuery {
    pub fn build(&self) -> Query {
        let mut where_clause = String::new();
        if let Some(filter) = self.filter.as_ref() {
            where_clause = format!("WHERE {}", filter.build());
        }

        let query = format!("{where_clause}");
        Query::new(query)
    }
}

pub struct CypherProject {
    expr: CypherExpression,
    alias: Option<Identifier>,
}

pub enum CypherSourceType {
    Node(String),
    Edge(String),
}

pub struct CypherQueryCompiler;

impl AlgebraFolder for CypherQueryCompiler {
    type Output = CypherQuery;
    type Error = CypherError;

    fn fold_scan(&mut self, scan: &Scan) -> Result<Self::Output, Self::Error> {
        match scan {
            Scan::CypherScan(cypher_scan) => Ok(CypherQuery {
                project: Vec::new(),
                filter: None,
            }),
            _ => Err(CypherError::Custom("Invalid scan".to_string())),
        }
    }

    fn fold_print(
        &mut self,
        print: &Print,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        Ok(input)
    }

    fn fold_project(
        &mut self,
        project: &Project,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        for expr in project.expressions.iter() {
            let param_expr = expr.expression.fold(&mut CypherExpressionCompiler)?;
            let project_expr = CypherProject {
                expr: param_expr,
                alias: expr.alias.clone(),
            };
            input.project.push(project_expr);
        }
        Ok(input)
    }

    fn fold_filter(
        &mut self,
        filter: &Filter,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let expr = filter.expression.fold(&mut CypherExpressionCompiler)?;
        input.filter = Some(expr);
        Ok(input)
    }

    fn fold_window(
        &mut self,
        window: &Window,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        todo!()
    }

    fn fold_aggregate(
        &mut self,
        aggregate: &hyperion_lang::algebra::Aggregate,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        todo!()
    }
}

pub struct CypherExpressionCompiler;

pub enum CypherExpression {
    PlaceHolder(usize),
    Raw(String),
    Literal(Value),
    Identifier(Identifier),
    Parentheses(Box<CypherExpression>),
    Unary {
        op: String,
        input: Box<CypherExpression>,
    },
    Binary {
        op: String,
        left: Box<CypherExpression>,
        right: Box<CypherExpression>,
    },
}

impl CypherExpression {
    pub fn build(&self) -> String {
        match self {
            CypherExpression::PlaceHolder(counter) => format!("${counter}"),
            CypherExpression::Raw(string) => string.to_owned(),
            CypherExpression::Literal(value) => match value {
                Value::Null => "NULL".to_string(),
                Value::Boolean(boolean) => match boolean {
                    true => "TRUE".to_string(),
                    false => "FALSE".to_string(),
                },
                Value::Integer(integer) => format!("{integer}"),
                Value::Float(float) => format!("{float}"),
                Value::String(string) => format!("\"{string}\""),
                // Unsupported currently
                Value::Bytes(_) => todo!(),
                Value::Timestamp(_) => todo!(),
                Value::Array(_) => todo!(),
                Value::Map(_) => todo!(),
                Value::Node(_) => todo!(),
                Value::Edge(_) => todo!(),
            },
            CypherExpression::Identifier(identifier) => identifier.clone().to_string(),
            CypherExpression::Parentheses(cypher_expression) => {
                format!("({})", cypher_expression.build())
            }
            CypherExpression::Unary { op, input } => format!("{op}({})", input.build()),
            CypherExpression::Binary { op, left, right } => {
                format!("{} {op} {}", left.build(), right.build())
            }
        }
    }
}

impl ExpressionFolder for CypherExpressionCompiler {
    type Output = CypherExpression;
    type Error = CypherError;

    fn fold_escape(&mut self, escape: &Escape) -> Result<Self::Output, Self::Error> {
        if escape.get_identifier().ne(&StoreIdentifier::CYPHER) {
            return Err(CypherError::Custom(format!(
                "Expected identifier {} got {}",
                StoreIdentifier::CYPHER,
                escape.get_identifier()
            )));
        }
        Ok(CypherExpression::Raw(escape.to_string()))
    }

    fn fold_literal(&mut self, literal: &Value) -> Result<Self::Output, Self::Error> {
        Ok(CypherExpression::Literal(literal.to_owned()))
    }

    fn fold_identifier(&mut self, target: &Identifier) -> Result<Self::Output, Self::Error> {
        Ok(CypherExpression::Identifier(target.to_owned()))
    }

    fn fold_field_reference(
        &mut self,
        field_reference: &hyperion_lang::expression::expression::FieldReference,
    ) -> Result<Self::Output, Self::Error> {
        todo!()
    }

    fn fold_placeholder(
        &mut self,
        placeholder: &hyperion_lang::expression::Placeholder,
    ) -> Result<Self::Output, Self::Error> {
        todo!()
    }

    fn fold_nullary_expression(
        &mut self,
        op: &hyperion_lang::expression::NullExpOp,
    ) -> Result<Self::Output, Self::Error> {
        todo!()
    }

    fn fold_unary_expression(
        &mut self,
        op: &UnExpOp,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let s = match op {
            UnExpOp::Abs => "abs",
            UnExpOp::Avg => "avg",
            UnExpOp::Ceiling => "ceil",
            UnExpOp::Count => "count",
            UnExpOp::Exp => "exp",
            UnExpOp::Floor => "floor",
            UnExpOp::Max => "max",
            UnExpOp::Min => "min",
            UnExpOp::Sign => "sign",
            UnExpOp::Sqrt => "sqrt",
            UnExpOp::Square => todo!(),
            UnExpOp::Sum => "sum",
        };

        Ok(CypherExpression::Unary {
            op: s.to_string(),
            input: Box::new(input),
        })
    }

    fn fold_binary_expression(
        &mut self,
        op: &BinExpOp,
        input_left: Self::Output,
        input_right: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let s = match op {
            BinExpOp::Eq => "=",
            BinExpOp::Geq => "<=",
            BinExpOp::Leq => ">=",
            BinExpOp::Between => todo!(),
        };

        Ok(CypherExpression::Binary {
            op: s.to_string(),
            left: Box::new(input_left),
            right: Box::new(input_right),
        })
    }
}
