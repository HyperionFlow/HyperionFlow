use hyperion_value::Value;

use crate::{
    algebra::{Aggregate, Filter, Print, Project, Scan, Window},
    error::ASTError,
    expression::{
        BinExpOp, Escape, Identifier, NullExpOp, Placeholder, UnExpOp, expression::FieldReference,
    },
};

/// The AlgebraFolder trait.
/// Allows for the folding of the algebraic definitions defined in [`Algebra`] over a tree structure.
/// The fold occurs from bottom up, where the function receives its children in the tree as input.
pub trait AlgebraFolder {
    type Output;
    type Error: From<ASTError>;

    /// Fold of the [`Algebra::Scan`] type.
    /// The [`StoreScan`] is a leaf node algebra definition and therefor has no input
    fn fold_scan(&mut self, scan: &Scan) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Algebra::Print`] type.
    /// The [`StorePrint`] is a root node algebra definition
    fn fold_print(
        &mut self,
        print: &Print,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Algebra::Project`] type.
    fn fold_project(
        &mut self,
        project: &Project,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Algebra::Filter`] type.
    fn fold_filter(
        &mut self,
        filter: &Filter,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Algebra::Window`] type.
    fn fold_window(
        &mut self,
        window: &Window,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Algebra::Aggregate`] type.
    fn fold_aggregate(
        &mut self,
        aggregate: &Aggregate,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error>;
}

/// The ExpressionFolder trait.
/// Allows for the folding of the expression definitions defined in [`Expression`] over a tree structure.
/// The fold occurs from bottom up, where the function receives its children in the tree as input.
pub trait ExpressionFolder {
    type Output;
    type Error: From<ASTError>;

    /// Fold of the [`Expression:Escape`] type.
    /// The `Escape` is a leaf node expression.
    fn fold_escape(&mut self, escape: &Escape) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Expression::Literal`] type.
    /// The `Literal` is a leaf node expression.
    fn fold_literal(&mut self, literal: &Value) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Expression::Identifier`] type.
    /// The `Identifier` is a leaf node expression.
    fn fold_identifier(&mut self, identifier: &Identifier) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Expression::FieldReference`] type.
    /// The `FieldReference` is a leaf node expression.
    fn fold_field_reference(
        &mut self,
        field_reference: &FieldReference,
    ) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Expression::Placeholder`] type.
    /// The `Placeholder` is a leaf node expression
    fn fold_placeholder(&mut self, placeholder: &Placeholder) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Expression::Nullary`] type.
    /// The `Nullary` is a leaf node expression.
    fn fold_nullary_expression(&mut self, op: &NullExpOp) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Expression::Unary`] type.
    fn fold_unary_expression(
        &mut self,
        op: &UnExpOp,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error>;

    /// Fold of the [`Expression::Binary`] type.
    fn fold_binary_expression(
        &mut self,
        op: &BinExpOp,
        input_left: Self::Output,
        input_right: Self::Output,
    ) -> Result<Self::Output, Self::Error>;
}
