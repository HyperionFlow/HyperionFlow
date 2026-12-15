use std::mem;

use hyperion_lang::{
    algebra::{Aggregate, Filter, Print, Project, Scan, Window},
    expression::{
        AliasExpression, Escape, Expression, Field, Identifier, NullExpOp, Placeholder,
        SystemField, expression::FieldReference,
    },
    expression_ast::LogicalExpression,
    visitor::{AlgebraMutVisitor, ExpressionMutVisitor},
};
use hyperion_value::Value;

use crate::runtime::engine::EngineError;

pub struct RuntimeExpressionVisitor {
    window_keyword: &'static str,
    key_keyword: &'static str,
    ingestion_time_keyword: &'static str,
    processing_time_keyword: &'static str,
}

impl Default for RuntimeExpressionVisitor {
    fn default() -> Self {
        Self {
            window_keyword: "window",
            key_keyword: "_key",
            ingestion_time_keyword: "_ingestion_time",
            processing_time_keyword: "_processing_time",
        }
    }
}

impl ExpressionMutVisitor for RuntimeExpressionVisitor {
    type Output = ();
    type Error = EngineError;

    fn visit_escape(&mut self, escape: &mut Escape) -> Result<Self::Output, Self::Error> {
        Ok(())
    }

    fn visit_literal(&mut self, literal: &mut Value) -> Result<Self::Output, Self::Error> {
        Ok(())
    }

    fn visit_identifier(
        &mut self,
        identifier: &mut Identifier,
    ) -> Result<Self::Output, Self::Error> {
        Ok(())
    }

    fn visit_field_reference(
        &mut self,
        field_reference: &mut FieldReference,
    ) -> Result<Self::Output, Self::Error> {
        match field_reference {
            FieldReference::SystemField(system_field) => match system_field {
                SystemField::Window => {
                    let mut field = FieldReference::Field(Field::from(self.window_keyword));
                    mem::swap(field_reference, &mut field);
                }
                SystemField::Key => {
                    let mut field = FieldReference::Field(Field::from(self.key_keyword));
                    mem::swap(field_reference, &mut field);
                }
                SystemField::ProcessingTime => {
                    let mut field =
                        FieldReference::Field(Field::from(self.processing_time_keyword));
                    mem::swap(field_reference, &mut field);
                }
                SystemField::IngestionTime => {
                    let mut field = FieldReference::Field(Field::from(self.ingestion_time_keyword));
                    mem::swap(field_reference, &mut field);
                }
            },
            _ => (),
        }
        Ok(())
    }

    fn visit_placeholder(
        &mut self,
        placeholder: &mut Placeholder,
    ) -> Result<Self::Output, Self::Error> {
        Ok(())
    }

    fn visit_nullary(&mut self, nullary: &mut NullExpOp) -> Result<Self::Output, Self::Error> {
        Ok(())
    }

    fn visit_unary(
        &mut self,
        nullary: &mut hyperion_lang::expression::UnExpOp,
    ) -> Result<Self::Output, Self::Error> {
        Ok(())
    }

    fn visit_binary(
        &mut self,
        binary: &mut hyperion_lang::expression::BinExpOp,
    ) -> Result<Self::Output, Self::Error> {
        Ok(())
    }
}

/// The Runtime visitor.
///
/// Strictly used for the implementation of the [`AlgebraMutVisitor`] to alter the logical plan for the runtime
pub struct RuntimeAlgebraVisitor {
    // Default time column used during windowing operations.
    // Default is the ingestion time set at the source of the pipeline
    pub default_time_column: &'static str,
    // Default current timestamp column name.
    pub current_timestamp_column: &'static str,

    has_time_window: bool,
    window_begin_column: &'static str,
    window_end_column: &'static str,
}

impl Default for RuntimeAlgebraVisitor {
    fn default() -> Self {
        Self {
            default_time_column: "_ingestion_time",
            current_timestamp_column: "_processing_time",
            has_time_window: false,
            window_begin_column: "window_begin",
            window_end_column: "window_end",
        }
    }
}

impl AlgebraMutVisitor for RuntimeAlgebraVisitor {
    type Output = ();
    type Error = EngineError;

    fn visit_scan_mut(&mut self, _scan: &mut Scan) -> Result<Self::Output, Self::Error> {
        Ok(())
    }

    fn visit_print_mut(&mut self, _print: &mut Print) -> Result<Self::Output, Self::Error> {
        Ok(())
    }

    fn visit_project_mut(&mut self, project: &mut Project) -> Result<Self::Output, Self::Error> {
        for part in project.expressions.iter_mut() {
            part.expression
                .accept_mut(&mut RuntimeExpressionVisitor::default())?;
        }

        // Inject the `_processing_time` field into the projection plan
        let logical = AliasExpression {
            expression: LogicalExpression::from(Expression::Nullary {
                op: NullExpOp::CurrentTimestamp,
            }),
            alias: Some(Identifier::from(self.current_timestamp_column)),
        };
        project.expressions.push(logical);

        // If a time window is present in the plan, add begin and end window placeholders for the table
        if self.has_time_window {
            let begin = AliasExpression {
                expression: LogicalExpression::from(Expression::Placeholder(Placeholder::from(
                    "__BEGIN_WINDOW__",
                ))),
                alias: Some(Identifier::from(self.window_begin_column)),
            };

            let end = AliasExpression {
                expression: LogicalExpression::from(Expression::Placeholder(Placeholder::from(
                    "__END_WINDOW__",
                ))),
                alias: Some(Identifier::from(self.window_end_column)),
            };

            project.expressions.push(begin);
            project.expressions.push(end);
        }

        Ok(())
    }

    fn visit_filter_mut(&mut self, _filter: &mut Filter) -> Result<Self::Output, Self::Error> {
        _filter
            .expression
            .accept_mut(&mut RuntimeExpressionVisitor::default())
    }

    fn visit_window_mut(&mut self, window: &mut Window) -> Result<Self::Output, Self::Error> {
        // Set the default time column
        match window {
            Window::CountWindow { column, size: _ } => {
                if column.is_none() {
                    column.replace(FieldReference::Field(Field::from(self.default_time_column)));
                }
            }
            Window::TumbleWindow {
                column,
                size: _,
                unit: _,
            } => {
                if column.is_none() {
                    column.replace(FieldReference::Field(Field::from(self.default_time_column)));
                }
                self.has_time_window = true;
            }
        }
        Ok(())
    }

    fn visit_aggregate_mut(&mut self, _aggregate: &Aggregate) -> Result<Self::Output, Self::Error> {
        Ok(())
    }
}
