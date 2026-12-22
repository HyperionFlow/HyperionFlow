use std::ops::Add;

use hyperion_lang::{
    algebra::{Aggregate, Filter, Print, Project, Scan, Window},
    expression::{
        BinExpOp, Escape, Identifier, NullExpOp, Placeholder, SystemField, UnExpOp,
        escape::StoreIdentifier, expression::FieldReference,
    },
    folder::{AlgebraFolder, ExpressionFolder},
    scan_mode::ScanMode,
};
use hyperion_value::Value;
use indexmap::{Equivalent, IndexMap};
use tracing::{span::Id, trace, warn};

use crate::{database_type::DatabaseType, error::SQLError};

#[derive(Debug)]
pub struct SQLQuery {
    pub insert: Option<SQLTarget>,
    pub project: IndexMap<Identifier, Option<SQLExpression>>,
    pub filter: Option<SQLExpression>,
    pub group_by: Vec<Identifier>,
    pub source: SQLSource,
}

#[derive(Debug)]
pub struct SQLAlias {
    expr: SQLExpression,
    alias: Option<Identifier>,
}

impl SQLQuery {
    pub fn get_target_columns(&self) -> Vec<Identifier> {
        self.project.keys().map(|k| k.to_owned()).collect()
    }
}

impl SQLQuery {
    pub fn build<DB: DatabaseType>(&self, db: &DB) -> Result<String, SQLError> {
        trace!("Building SQL query with {} type", DB::NAME);

        let rows: Vec<String> = self
            .project
            .iter()
            .map(|(name, expr)| {
                if let Some(expr) = expr {
                    format!("{} AS {}", expr.build(db), name.clone().to_string())
                } else {
                    format!("{}", name.clone().to_string())
                }
            })
            .collect();
        let rows = rows.join(", ");
        let rows = rows.trim();
        if rows.is_empty() {
            return Err(SQLError::Custom("Empty select clause".to_string()));
        }

        let select_clause = format!("SELECT {rows}");

        let from_clause = format!("FROM {}", self.source.table);

        let mut where_clause = String::new();
        if let Some(filter) = self.filter.as_ref() {
            let filter = filter.build(db);
            where_clause = format!("WHERE {filter}");
        }

        let mut insert_clause = String::new();
        if let Some(target) = self.insert.as_ref() {
            let values = target
                .columns
                .iter()
                .map(|t| t.clone().to_string())
                .collect::<Vec<String>>()
                .join(", ");
            insert_clause = format!("INSERT INTO {} ({})", target.table, values);
        }

        let group_by_columns = self
            .group_by
            .iter()
            .map(|t| t.clone().to_string())
            .collect::<Vec<String>>()
            .join(", ");

        let mut group_by_clause = String::new();
        if !group_by_columns.is_empty() {
            group_by_clause = format!("GROUP BY {group_by_columns}")
        }

        let q = vec![
            insert_clause,
            select_clause,
            from_clause,
            where_clause,
            group_by_clause,
        ]
        .into_iter()
        .filter(|c| !c.is_empty())
        .collect::<Vec<String>>()
        .join(" ")
        .trim()
        .to_string();

        Ok(q)
    }
}

#[derive(Debug)]
pub struct SQLSource {
    table: String,
}

#[derive(Debug)]
pub struct SQLTarget {
    table: String,
    columns: Vec<Identifier>,
}

pub struct SQLQueryCompiler {
    system_field_resolver: SystemFieldResolver,
    placeholder_allocator: PlaceholderAllocator,
    scan_mode: ScanMode,
}

impl SQLQueryCompiler {
    pub fn new(resolver: SystemFieldResolver, scan_mode: ScanMode) -> Self {
        SQLQueryCompiler {
            system_field_resolver: resolver,
            placeholder_allocator: PlaceholderAllocator::new(),
            scan_mode,
        }
    }
}

impl SQLQueryCompiler {
    pub fn get_sql_expression_compiler<'comp>(&'comp mut self) -> SQLExpressionCompiler<'comp> {
        SQLExpressionCompiler {
            placeholder_allocator: &mut self.placeholder_allocator,
        }
    }
}

impl AlgebraFolder for SQLQueryCompiler {
    type Output = SQLQuery;
    type Error = SQLError;

    fn fold_scan(&mut self, scan: &Scan) -> Result<Self::Output, Self::Error> {
        let mut query = match scan {
            Scan::SQLScan(sql_scan) => SQLQuery {
                insert: None,
                project: IndexMap::new(),
                filter: None,
                group_by: Vec::new(),
                source: SQLSource {
                    table: sql_scan.table.to_owned(),
                },
            },
            _ => return Err(SQLError::UnsupportedType("Invalid scan".to_string())),
        };

        if let ScanMode::Incremental { cursor_field } = &self.scan_mode {
            // column >= X1
            let left = SQLExpression::Binary {
                op: String::from(">="),
                left: SQLExpression::Identifier(Identifier::from(cursor_field.to_owned())).into(),
                right: SQLExpression::PlaceHolder(self.placeholder_allocator.allocate()).into(),
            };
            // column <= X2
            let right = SQLExpression::Binary {
                op: String::from("<"),
                left: SQLExpression::Identifier(Identifier::from(cursor_field.to_owned())).into(),
                right: SQLExpression::PlaceHolder(self.placeholder_allocator.allocate()).into(),
            };
            // column >= X1 AND column <= X2 => column in range [X1, X2]
            let expr = SQLExpression::Binary {
                op: String::from("AND"),
                left: left.into(),
                right: right.into(),
            };
            query.filter = Some(expr);
        };

        Ok(query)
    }

    fn fold_print(
        &mut self,
        print: &Print,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let columns = input.get_target_columns();
        match print {
            Print::SQLPrint(sql_print) => {
                let target = SQLTarget {
                    table: sql_print.table.clone(),
                    columns,
                };
                input.insert = Some(target);
                Ok(input)
            }
            _ => Err(SQLError::UnsupportedType("Invalid print".to_string())),
        }
    }

    fn fold_project(
        &mut self,
        project: &Project,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let mut expr_compiler = self.get_sql_expression_compiler();
        for expr in project.expressions.iter() {
            let expr_res = expr.expression.fold(&mut expr_compiler)?;
            match expr_res {
                SQLExpression::Identifier(identifier) => {
                    if !input.project.contains_key(&identifier) {
                        input.project.insert(identifier, None);
                    }
                }
                _ => {
                    let alias = expr.alias.clone().unwrap();
                    if !input.project.contains_key(&alias) {
                        input
                            .project
                            .insert(expr.alias.clone().unwrap(), Some(expr_res));
                    }
                }
            };
        }
        Ok(input)
    }

    fn fold_filter(
        &mut self,
        filter: &Filter,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let expr = filter
            .expression
            .fold(&mut self.get_sql_expression_compiler())?;

        // If filter is already present, combine through AND clause
        if let Some(query_filter) = input.filter {
            input.filter = Some(SQLExpression::Binary {
                op: String::from("AND"),
                left: query_filter.into(),
                right: expr.into(),
            });
        } else {
            input.filter = Some(expr);
        }

        Ok(input)
    }

    fn fold_window(
        &mut self,
        window: &Window,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let expr = match window {
            // Count window only important for the runtime
            Window::CountWindow {
                column: opt_column,
                size: _,
            } => {
                if let Some(FieldReference::Field(column)) = opt_column {
                    let column = column.as_string();
                    // column >= X1
                    let left = SQLExpression::Binary {
                        op: String::from(">="),
                        left: SQLExpression::Identifier(Identifier::from(column.to_owned())).into(),
                        right: SQLExpression::PlaceHolder(self.placeholder_allocator.allocate())
                            .into(),
                    };
                    // column <= X2
                    let right = SQLExpression::Binary {
                        op: String::from("<="),
                        left: SQLExpression::Identifier(Identifier::from(column.to_owned())).into(),
                        right: SQLExpression::PlaceHolder(self.placeholder_allocator.allocate())
                            .into(),
                    };
                    // column >= X1 AND column <= X2 => column in range [X1, X2]
                    SQLExpression::Binary {
                        op: String::from("AND"),
                        left: left.into(),
                        right: right.into(),
                    }
                } else {
                    warn!("No column set for count window. Skipping parsing of count window.");
                    return Ok(input);
                }
            }
            // Tumble window translated into range query
            Window::TumbleWindow {
                column: opt_column,
                size: _,
                unit: _,
            } => {
                if let Some(FieldReference::Field(column)) = opt_column {
                    let column = column.as_string();
                    // column >= X1
                    let left = SQLExpression::Binary {
                        op: String::from(">="),
                        left: SQLExpression::Identifier(Identifier::from(column.to_owned())).into(),
                        right: SQLExpression::PlaceHolder(self.placeholder_allocator.allocate())
                            .into(),
                    };
                    // column <= X2
                    let right = SQLExpression::Binary {
                        op: String::from("<="),
                        left: SQLExpression::Identifier(Identifier::from(column.to_owned())).into(),
                        right: SQLExpression::PlaceHolder(self.placeholder_allocator.allocate())
                            .into(),
                    };
                    // column >= X1 AND column <= X2 => column in range [X1, X2]
                    SQLExpression::Binary {
                        op: String::from("AND"),
                        left: left.into(),
                        right: right.into(),
                    }
                } else {
                    warn!("No column set for tumble window. Skipping parsing of tumble window.");
                    return Ok(input);
                }
            }
        };
        // Swap root sql expression by combining former root with window through AND clause
        if let Some(filter) = input.filter.take() {
            let binary = SQLExpression::Binary {
                op: String::from("AND"),
                left: SQLExpression::Parentheses(filter.into()).into(),
                right: SQLExpression::Parentheses(expr.into()).into(),
            };
            input.filter = Some(binary)
        } else {
            input.filter = Some(expr);
        }
        Ok(input)
    }

    fn fold_aggregate(
        &mut self,
        aggregate: &Aggregate,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let expr = aggregate
            .expr
            .expression
            .fold(&mut self.get_sql_expression_compiler())?;
        let alias = aggregate.expr.alias.clone().unwrap();

        input.project.insert(alias, Some(expr));

        for field_reference in aggregate.group_by.fields.iter() {
            match field_reference {
                FieldReference::Field(field) => {
                    if field.is_nested() {
                        return Err(SQLError::InvalidNestedField(field.to_owned()));
                    }

                    input.group_by.push(Identifier::from(field.as_string()));
                }
                FieldReference::SystemField(system_field) => {
                    let vec = self.system_field_resolver.group_by(system_field)?;
                    for item in vec {
                        input.group_by.push(item.clone());
                        input.project.insert(item, None);
                    }
                }
            }
        }

        Ok(input)
    }
}

#[derive(Debug)]
pub enum SQLExpression {
    CurrentTimestamp,

    PlaceHolder(usize),
    Raw(String),
    Literal(Value),
    Identifier(Identifier),
    Parentheses(Box<SQLExpression>),
    Unary {
        op: String,
        input: Box<SQLExpression>,
    },
    Binary {
        op: String,
        left: Box<SQLExpression>,
        right: Box<SQLExpression>,
    },
}

impl SQLExpression {
    pub fn build<DB: DatabaseType>(&self, db: &DB) -> String {
        match self {
            SQLExpression::CurrentTimestamp => db.current_timestamp_function(),
            SQLExpression::PlaceHolder(counter) => format!("{}{}", DB::PLACEHOLDER, counter),
            SQLExpression::Raw(string) => string.to_owned(),
            SQLExpression::Literal(value) => match value {
                Value::Null => "NULL".to_string(),
                Value::Boolean(bool) => match bool {
                    true => "TRUE".to_string(),
                    false => "FALSE".to_string(),
                },
                Value::Bytes(bytes) => format!("B'{bytes}'"),
                Value::Integer(integer) => format!("{integer}"),
                Value::Float(float) => format!("{float}"),
                Value::String(string) => format!("\"{string}\""),
                // Unsupported currently
                Value::Timestamp(_) => todo!(),
                Value::Array(_) => todo!(),
                Value::Map(_) => todo!(),
                Value::Node(_) => todo!(),
                Value::Edge(_) => todo!(),
            },
            SQLExpression::Parentheses(expr) => {
                let inner = expr.build(db);
                format!("({inner})")
            }
            SQLExpression::Identifier(identifier) => identifier.clone().to_string(),
            SQLExpression::Unary { op, input } => {
                let inner = input.build(db);
                format!("{op}({inner})")
            }
            SQLExpression::Binary { op, left, right } => {
                let left_expr = left.build(db);
                let right_expr = right.build(db);
                format!("{left_expr} {op} {right_expr}")
            }
        }
    }
}

#[derive(Debug)]
pub struct SQLExpressionCompiler<'comp> {
    placeholder_allocator: &'comp mut PlaceholderAllocator,
}

impl<'comp> ExpressionFolder for SQLExpressionCompiler<'comp> {
    type Output = SQLExpression;
    type Error = SQLError;

    fn fold_escape(&mut self, escape: &Escape) -> Result<Self::Output, Self::Error> {
        if escape.get_identifier().ne(&StoreIdentifier::SQL) {
            return Err(SQLError::UnsupportedType(format!(
                "Invalid escape identifier. Expected {} got {}",
                StoreIdentifier::SQL,
                escape.get_identifier()
            )));
        }

        Ok(SQLExpression::Raw(escape.to_string()))
    }

    fn fold_literal(&mut self, literal: &Value) -> Result<Self::Output, Self::Error> {
        Ok(SQLExpression::Literal(literal.clone()))
    }

    fn fold_identifier(&mut self, target: &Identifier) -> Result<Self::Output, Self::Error> {
        Ok(SQLExpression::Identifier(target.to_owned()))
    }

    fn fold_placeholder(&mut self, placeholder: &Placeholder) -> Result<Self::Output, Self::Error> {
        Ok(SQLExpression::PlaceHolder(
            self.placeholder_allocator.allocate(),
        ))
        /*
        // TODO: Definitely change this. Currently just to check if this works
        match placeholder {
            Placeholder::BeginWindow => Ok(SQLExpression::PlaceHolder(
                self.placeholder_allocator.allocate(),
            )),
            Placeholder::EndWindow => Ok(SQLExpression::PlaceHolder(
                self.placeholder_allocator.allocate(),
            )),
            _ => panic!(),
        }*/
    }

    fn fold_nullary_expression(&mut self, op: &NullExpOp) -> Result<Self::Output, Self::Error> {
        match op {
            NullExpOp::CurrentTimestamp => Ok(SQLExpression::CurrentTimestamp),
        }
    }

    fn fold_unary_expression(
        &mut self,
        op: &UnExpOp,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let op_str = match op {
            UnExpOp::Abs => "ABS",
            UnExpOp::Avg => "AVG",
            UnExpOp::Ceiling => "CEILING",
            UnExpOp::Count => "COUNT",
            UnExpOp::Exp => "EXP",
            UnExpOp::Floor => "FLOOR",
            UnExpOp::Max => "MAX",
            UnExpOp::Min => "MIN",
            UnExpOp::Sign => "SIGN",
            UnExpOp::Sqrt => "SQRT",
            UnExpOp::Square => "SQUARE",
            UnExpOp::Sum => "SUM",
        };

        Ok(SQLExpression::Unary {
            op: op_str.to_string(),
            input: Box::new(input),
        })
    }

    fn fold_binary_expression(
        &mut self,
        op: &BinExpOp,
        input_left: Self::Output,
        input_right: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let op_str = match op {
            BinExpOp::Eq => "==",
            BinExpOp::Geq => ">=",
            BinExpOp::Leq => "<=",
            BinExpOp::Between => todo!(),
        };

        Ok(SQLExpression::Binary {
            op: op_str.to_string(),
            left: Box::new(input_left),
            right: Box::new(input_right),
        })
    }

    fn fold_field_reference(
        &mut self,
        field_reference: &FieldReference,
    ) -> Result<Self::Output, Self::Error> {
        match field_reference {
            FieldReference::Field(field) => {
                if field.is_nested() {
                    return Err(SQLError::InvalidNestedField(field.to_owned()));
                }

                Ok(SQLExpression::Identifier(Identifier::from(
                    field.as_string(),
                )))
            }
            FieldReference::SystemField(system_field) => {
                return Err(SQLError::InvalidSystemField(system_field.to_owned()));
            }
        }
    }
}

pub struct SystemFieldResolver {
    key: Identifier,
    ingestion_time: Identifier,
    processing_time: Identifier,
}

impl SystemFieldResolver {
    pub fn new(key: String, ingestion_time: String, processing_time: String) -> Self {
        Self {
            key: Identifier::from(key),
            ingestion_time: Identifier::from(ingestion_time),
            processing_time: Identifier::from(processing_time),
        }
    }

    pub fn expression(&self, field: &SystemField) -> Result<Identifier, SQLError> {
        let column = match field {
            SystemField::Window => todo!(),
            SystemField::Key => &self.key,
            SystemField::ProcessingTime => &self.processing_time,
            SystemField::IngestionTime => &self.ingestion_time,
        };

        Ok(column.clone())
    }

    pub fn group_by(&self, field: &SystemField) -> Result<Vec<Identifier>, SQLError> {
        match field {
            SystemField::Window => Ok(vec![]),
            _ => {
                let expr = self.expression(field)?;
                Ok(vec![expr])
            }
        }
    }
}

#[derive(Debug)]
pub struct PlaceholderAllocator {
    current: usize,
}

impl PlaceholderAllocator {
    pub fn new() -> Self {
        Self { current: 0 }
    }

    pub fn allocate(&mut self) -> usize {
        self.current += 1;
        self.current
    }
}
