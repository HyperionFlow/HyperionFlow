use hyperion_value::Value;

use crate::{
    algebra::{Aggregate, Filter, Print, Project, Scan, Window},
    error::ASTError,
    expression::{
        BinExpOp, Escape, Identifier, NullExpOp, Placeholder, UnExpOp, expression::FieldReference,
    },
};

pub trait ExpressionMutVisitor {
    type Output;
    type Error: From<ASTError>;

    fn visit_escape(&mut self, escape: &mut Escape) -> Result<Self::Output, Self::Error>;
    fn visit_literal(&mut self, literal: &mut Value) -> Result<Self::Output, Self::Error>;
    fn visit_identifier(
        &mut self,
        identifier: &mut Identifier,
    ) -> Result<Self::Output, Self::Error>;
    fn visit_field_reference(
        &mut self,
        field_reference: &mut FieldReference,
    ) -> Result<Self::Output, Self::Error>;
    fn visit_placeholder(
        &mut self,
        placeholder: &mut Placeholder,
    ) -> Result<Self::Output, Self::Error>;
    fn visit_nullary(&mut self, nullary: &mut NullExpOp) -> Result<Self::Output, Self::Error>;
    fn visit_unary(&mut self, nullary: &mut UnExpOp) -> Result<Self::Output, Self::Error>;
    fn visit_binary(&mut self, binary: &mut BinExpOp) -> Result<Self::Output, Self::Error>;
}

pub trait AlgebraVisitor {
    type Output;
    type Error: From<ASTError>;

    fn visit_scan(&mut self, scan: &Scan) -> Result<Self::Output, Self::Error>;
    fn visit_print(&mut self, print: &Print) -> Result<Self::Output, Self::Error>;
    fn visit_project(&mut self, project: &Project) -> Result<Self::Output, Self::Error>;
    fn visit_filter(&mut self, filter: &Filter) -> Result<Self::Output, Self::Error>;
    fn visit_window(&mut self, window: &Window) -> Result<Self::Output, Self::Error>;
    fn visit_aggregate(&mut self, aggregate: &Aggregate) -> Result<Self::Output, Self::Error>;
}

pub trait AlgebraMutVisitor {
    type Output;
    type Error: From<ASTError>;

    fn visit_scan_mut(&mut self, scan: &mut Scan) -> Result<Self::Output, Self::Error>;
    fn visit_print_mut(&mut self, print: &mut Print) -> Result<Self::Output, Self::Error>;
    fn visit_project_mut(&mut self, project: &mut Project) -> Result<Self::Output, Self::Error>;
    fn visit_filter_mut(&mut self, filter: &mut Filter) -> Result<Self::Output, Self::Error>;
    fn visit_window_mut(&mut self, window: &mut Window) -> Result<Self::Output, Self::Error>;
    fn visit_aggregate_mut(
        &mut self,
        aggregate: &mut Aggregate,
    ) -> Result<Self::Output, Self::Error>;
}
