use hyperion_lang::{
    algebra::{Filter, Print, Project, Scan, Window},
    arena_tree::{ArenaTree, Ref},
    error::ASTError,
    expression::{BinExpOp, Escape, Identifier, UnExpOp, escape::StoreIdentifier},
    expression_ast::LogicalExpression,
    folder::{AlgebraFolder, ExpressionFolder},
};
use hyperion_value::Value;
use mongodb::bson::{self, Binary, Bson, Document, doc};
use thiserror::Error;
use tracing::warn;

#[derive(Debug, Error)]
pub enum MQLError {
    #[error("{0}")]
    ASTError(#[from] ASTError),
    #[error("{0}")]
    Custom(String),
}

#[derive(Debug)]
pub struct ParameterisedMQLQuery {
    left: Vec<Document>,
    parameterised: Document,
    right: Vec<Document>,
}

impl ParameterisedMQLQuery {
    pub fn set(&self) -> Vec<Document> {
        let resolved_document = Document::new();
        let mut left = self.left.clone();
        left.push(resolved_document);
        left.append(&mut self.right.clone());
        left
    }
}

#[derive(Debug)]
pub struct MQLQuery {
    target: Option<MQLTarget>,
    project: Vec<MQLProject>,
    filter: Option<ParameterisedMQLExpression>,
    source: MQLSource,
}

#[derive(Debug)]
pub struct MQLProject {
    pub expr: ParameterisedMQLExpression,
    pub alias: Option<Identifier>,
}

#[derive(Debug)]
pub struct MQLTarget {
    collection: String,
}

#[derive(Debug)]
pub struct MQLSource {
    collection: String,
}

impl MQLQuery {
    /// Build the MQL query into an aggregate pipeline query.
    /// Returns the source collection and the aggregate pipeline
    pub fn build(&self) -> (String, Vec<Document>) {
        let mut pipeline = Vec::new();

        let mut document = Document::new();
        for p in self.project.iter() {
            if let Some(field) = p.alias.as_ref() {
                document.insert(field.clone().to_string(), p.expr.build());
            } else {
                let s = p.expr.build();
                let s = s.as_str().unwrap(); //.to_string();
                let s = s.replace("$", "");
                document.insert(s, 1);
            };
        }
        let project = doc! { "$project" : document };
        pipeline.push(project);

        if let Some(target) = self.target.as_ref() {
            let collection = &target.collection;
            let d = doc! { "$merge": { "into": collection } };
            pipeline.push(d);
        }

        (self.source.collection.clone(), pipeline)
    }
}

pub struct MQLQueryCompiler;

impl AlgebraFolder for MQLQueryCompiler {
    type Output = MQLQuery;
    type Error = MQLError;

    fn fold_scan(&mut self, scan: &Scan) -> Result<Self::Output, Self::Error> {
        match scan {
            Scan::MQLScan(mqlscan) => Ok(MQLQuery {
                target: None,
                filter: None,
                project: Vec::new(),
                source: MQLSource {
                    collection: mqlscan.collection.clone(),
                },
            }),
            _ => Err(MQLError::Custom("Invalid scan".to_string())),
        }
    }

    fn fold_print(
        &mut self,
        print: &Print,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        match print {
            Print::MQLPrint(mqlprint) => {
                let target = MQLTarget {
                    collection: mqlprint.collection.clone(),
                };
                input.target = Some(target);
                Ok(input)
            }
            _ => Err(MQLError::Custom("Invalid print".to_string())),
        }
    }

    fn fold_project(
        &mut self,
        project: &Project,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        for expr in project.expressions.iter() {
            let param_expr = MQLExpressionCompiler::compile(&expr.expression)?;
            let project_expr = MQLProject {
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
        let expr = MQLExpressionCompiler::compile(&filter.expression)?;
        input.filter = Some(expr);
        Ok(input)
    }

    fn fold_window(
        &mut self,
        window: &Window,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        match window {
            Window::CountWindow {
                column: opt_column,
                size: _,
            } => {
                if let Some(column) = opt_column {
                    let mut param_expr = ParameterisedMQLExpression::new();

                    let lower_target =
                        MQLExpression::Identifier(Identifier::from(column.to_owned()));
                    let lower_target_ref = param_expr.tree.add(lower_target);

                    let lower_placeholder = MQLExpression::PlaceHolder(1);
                    let lower_placeholder_ref = param_expr.tree.add(lower_placeholder);

                    let lower_binary = MQLExpression::Binary {
                        op: "gte".to_string(),
                        left: lower_target_ref,
                        right: lower_placeholder_ref,
                    };
                    let lower_binary_ref = param_expr.tree.add(lower_binary);

                    let upper_target =
                        MQLExpression::Identifier(Identifier::from(column.to_owned()));
                    let upper_target_ref = param_expr.tree.add(upper_target);

                    let upper_placeholder = MQLExpression::PlaceHolder(2);
                    let upper_placeholder_ref = param_expr.tree.add(upper_placeholder);

                    let upper_binary = MQLExpression::Binary {
                        op: "lte".to_string(),
                        left: upper_target_ref,
                        right: upper_placeholder_ref,
                    };
                    let upper_binary_ref = param_expr.tree.add(upper_binary);

                    let window_expr = MQLExpression::Binary {
                        op: "and".to_string(),
                        left: lower_binary_ref,
                        right: upper_binary_ref,
                    };
                    param_expr.tree.add(window_expr);
                    input.filter = Some(param_expr);
                    Ok(input)
                } else {
                    warn!("No column set for count window. Skipping parsing of count window.");
                    return Ok(input);
                }
            }
            Window::TumbleWindow {
                column: opt_column,
                size: _,
                unit: _,
            } => {
                if let Some(column) = opt_column {
                    let mut param_expr = ParameterisedMQLExpression::new();

                    let lower_target =
                        MQLExpression::Identifier(Identifier::from(column.to_owned()));
                    let lower_target_ref = param_expr.tree.add(lower_target);

                    let lower_placeholder = MQLExpression::PlaceHolder(1);
                    let lower_placeholder_ref = param_expr.tree.add(lower_placeholder);

                    let lower_binary = MQLExpression::Binary {
                        op: "gte".to_string(),
                        left: lower_target_ref,
                        right: lower_placeholder_ref,
                    };
                    let lower_binary_ref = param_expr.tree.add(lower_binary);

                    let upper_target =
                        MQLExpression::Identifier(Identifier::from(column.to_owned()));
                    let upper_target_ref = param_expr.tree.add(upper_target);

                    let upper_placeholder = MQLExpression::PlaceHolder(2);
                    let upper_placeholder_ref = param_expr.tree.add(upper_placeholder);

                    let upper_binary = MQLExpression::Binary {
                        op: "lte".to_string(),
                        left: upper_target_ref,
                        right: upper_placeholder_ref,
                    };
                    let upper_binary_ref = param_expr.tree.add(upper_binary);

                    let window_expr = MQLExpression::Binary {
                        op: "and".to_string(),
                        left: lower_binary_ref,
                        right: upper_binary_ref,
                    };
                    param_expr.tree.add(window_expr);
                    input.filter = Some(param_expr);
                    Ok(input)
                } else {
                    warn!("No column set for count window. Skipping parsing of count window.");
                    return Ok(input);
                }
            }
        }
    }

    fn fold_aggregate(
        &mut self,
        aggregate: &hyperion_lang::algebra::Aggregate,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        todo!()
    }
}

#[derive(Debug)]
pub enum MQLExpression {
    Raw(Document),
    Literal(Bson),
    Identifier(Identifier),
    PlaceHolder(usize),
    Unary { op: String, input: Ref },
    Binary { op: String, left: Ref, right: Ref },
}

/// The Parameterised MQL expression.
/// Holds a MQL compiled expression with references to the [`MQLExpression::PlaceHolder`] fields
#[derive(Debug)]
pub struct ParameterisedMQLExpression {
    tree: ArenaTree<MQLExpression>,
    placeholders: Vec<Ref>,
}

impl ParameterisedMQLExpression {
    pub fn new() -> Self {
        Self {
            tree: ArenaTree::default(),
            placeholders: Vec::new(),
        }
    }

    /// Set the expression at the specific placeholder value
    pub fn set(&mut self, index: usize, expr: MQLExpression) {
        let placeholder_ref = self.placeholders.remove(index);
        self.tree.replace(placeholder_ref, expr);
    }

    /// If the expression has any placeholder values in its definition.
    pub fn has_args(&self) -> bool {
        self.placeholders.len() != 0
    }

    pub fn build(&self) -> Bson {
        if self.has_args() {
            panic!(
                "Cannot build Parameterised MQL expression as it still has placeholder expressions"
            );
        }

        if let Some(root) = self.tree.get_root() {
            self.build_recurse(*root)
        } else {
            panic!("No root for tree");
        }
    }

    fn build_recurse(&self, index: Ref) -> Bson {
        match self.tree.get_unchecked(index) {
            MQLExpression::Raw(document) => Bson::Document(document.to_owned()),
            MQLExpression::Unary { op, input } => {
                let inner = self.build_recurse(*input);
                let key = format!("${op}");
                Bson::Document(doc! { key: inner })
            }
            MQLExpression::Binary { op, left, right } => {
                let inner_left = self.build_recurse(*left);
                let inner_right = self.build_recurse(*right);
                let key = format!("${op}");
                Bson::Document(doc! { key: [ inner_left, inner_right ] })
            }
            MQLExpression::Literal(bson) => bson.to_owned(),
            MQLExpression::Identifier(identifier) => {
                Bson::String(format!("${}", identifier.clone().to_string()))
            }
            MQLExpression::PlaceHolder(_) => todo!(),
        }
    }
}

/// The MQL expression compiler.
/// Is a stateful compiler holding a [`ParameterisedMQLExpression`], mutating it during the folding of the expression.
pub struct MQLExpressionCompiler {
    expr: ParameterisedMQLExpression,
}

impl MQLExpressionCompiler {
    /// Compile a [`LogicalExpression`] into a [`ParameterisedMQLExpression`]
    pub fn compile(expr: &LogicalExpression) -> Result<ParameterisedMQLExpression, MQLError> {
        let mut compiler = Self {
            expr: ParameterisedMQLExpression::new(),
        };
        let root = expr.fold(&mut compiler)?;
        compiler.expr.tree.set_root(root);

        Ok(compiler.expr)
    }
}

impl ExpressionFolder for MQLExpressionCompiler {
    type Output = Ref;
    type Error = MQLError;

    fn fold_escape(&mut self, escape: &Escape) -> Result<Self::Output, Self::Error> {
        if escape.get_identifier().ne(&StoreIdentifier::MQL) {
            return Err(MQLError::Custom(format!(
                "Invalid escape identifier. Expected {} got {}",
                StoreIdentifier::MQL,
                escape.get_identifier()
            )));
        }
        let doc =
            bson::to_document(&escape.to_string()).map_err(|e| MQLError::Custom(e.to_string()))?;
        let expr = MQLExpression::Raw(doc);
        let index = self.expr.tree.add(expr);

        Ok(index)
    }

    fn fold_literal(&mut self, literal: &Value) -> Result<Self::Output, Self::Error> {
        let b = match literal {
            Value::Null => Bson::Null,
            Value::Boolean(boolean) => Bson::Boolean(*boolean),
            Value::Bytes(bytes) => Bson::Binary(Binary {
                subtype: bson::spec::BinarySubtype::Generic,
                bytes: bytes.to_owned().as_vec(),
            }),
            Value::Integer(integer) => Bson::Int64(integer.as_i64()),
            Value::Float(float) => Bson::Double(float.as_f64()),
            Value::String(string) => Bson::String(string.to_owned()),
            Value::Timestamp(_) => todo!(),
            Value::Array(_) => todo!(),
            Value::Map(_) => todo!(),
            Value::Node(_) => todo!(),
            Value::Edge(_) => todo!(),
        };

        let expr = MQLExpression::Literal(b);
        let index = self.expr.tree.add(expr);

        Ok(index)
    }

    fn fold_identifier(&mut self, target: &Identifier) -> Result<Self::Output, Self::Error> {
        let expr = MQLExpression::Identifier(target.clone());
        let index = self.expr.tree.add(expr);

        Ok(index)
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
        let op_str = match op {
            UnExpOp::Abs => "abs",
            UnExpOp::Avg => "avg",
            UnExpOp::Ceiling => "ceil",
            UnExpOp::Count => todo!(),
            UnExpOp::Exp => "exp",
            UnExpOp::Floor => "floor",
            UnExpOp::Max => "max",
            UnExpOp::Min => "min",
            UnExpOp::Sign => todo!(),
            UnExpOp::Sqrt => "sqrt",
            UnExpOp::Square => todo!(),
            UnExpOp::Sum => "sum",
        };

        let expr = MQLExpression::Unary {
            op: op_str.to_string(),
            input,
        };
        let index = self.expr.tree.add(expr);

        Ok(index)
    }

    fn fold_binary_expression(
        &mut self,
        op: &BinExpOp,
        input_left: Self::Output,
        input_right: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        let op_str = match op {
            BinExpOp::Eq => "eq",
            BinExpOp::Geq => "gte",
            BinExpOp::Leq => "lte",
            BinExpOp::Between => todo!(),
        };

        let expr = MQLExpression::Binary {
            op: op_str.to_string(),
            left: input_left,
            right: input_right,
        };
        let index = self.expr.tree.add(expr);

        Ok(index)
    }

    fn fold_placeholder(
        &mut self,
        placeholder: &hyperion_lang::expression::Placeholder,
    ) -> Result<Self::Output, Self::Error> {
        todo!()
    }
}
