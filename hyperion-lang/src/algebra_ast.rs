use hyperion_value::Integer;
use pest::iterators::Pair;
use tracing::trace;

use crate::{
    algebra::{Aggregate, Algebra, Filter, Print, Project, Scan, Window, algebra::UnaryAlgebra},
    arena_tree::{ArenaTree, Ref},
    error::ASTError,
    folder::AlgebraFolder,
    visitor::{AlgebraMutVisitor, AlgebraVisitor},
};

#[derive(Debug, Default)]
pub struct LogicalPlan {
    pub(crate) tree: ArenaTree<Algebra>,
}

impl LogicalPlan {
    pub fn accept<V: AlgebraVisitor>(&self, visitor: &mut V) -> Result<V::Output, V::Error> {
        if let Some(root) = self.tree.get_root() {
            self.visit_algebra(*root, visitor)
        } else {
            Err(ASTError::ParsingError(String::from("No root node set for algebra tree")).into())
        }
    }

    pub fn visit_algebra<V: AlgebraVisitor>(
        &self,
        index: Ref,
        visitor: &mut V,
    ) -> Result<V::Output, V::Error> {
        if let Some(alg) = self.tree.get(index) {
            match alg {
                Algebra::Print { print, input } => {
                    self.visit_algebra(*input, visitor)?;
                    visitor.visit_print(print)
                }
                Algebra::Scan(store_scan) => visitor.visit_scan(store_scan),
                Algebra::Unary { alg, input } => {
                    self.visit_algebra(*input, visitor)?;
                    match alg {
                        UnaryAlgebra::Filter(filter) => visitor.visit_filter(filter),
                        UnaryAlgebra::Project(project) => visitor.visit_project(project),
                        UnaryAlgebra::Window(window) => visitor.visit_window(window),
                        UnaryAlgebra::Aggregate(aggregate) => visitor.visit_aggregate(aggregate),
                    }
                }
                Algebra::Binary {
                    alg: _,
                    left: _,
                    right: _,
                } => todo!(),
            }
        } else {
            Err(ASTError::ParsingError(format!("Invalid index {}", index)).into())
        }
    }

    pub fn accept_mut<V: AlgebraMutVisitor>(
        &mut self,
        visitor: &mut V,
    ) -> Result<V::Output, V::Error> {
        if let Some(root) = self.tree.get_root() {
            self.visit_algebra_mut(*root, visitor)
        } else {
            Err(ASTError::ParsingError(String::from("No root node set for algebra tree")).into())
        }
    }

    fn visit_algebra_mut<V: AlgebraMutVisitor>(
        &mut self,
        index: Ref,
        visitor: &mut V,
    ) -> Result<V::Output, V::Error> {
        let refs = match self.tree.get(index) {
            Some(Algebra::Print { print: _, input }) => {
                vec![input.clone()]
            }
            Some(Algebra::Scan(_)) => vec![],
            Some(Algebra::Unary { alg: _, input }) => vec![input.clone()],
            Some(Algebra::Binary {
                alg: _,
                left,
                right,
            }) => vec![left.clone(), right.clone()],
            None => return Err(ASTError::ParsingError(format!("Invalid index {}", index)).into()),
        };

        for ref_i in refs {
            self.visit_algebra_mut(ref_i, visitor)?;
        }

        match self.tree.get_mut(index) {
            Some(Algebra::Print { print, input: _ }) => visitor.visit_print_mut(print),
            Some(Algebra::Scan(store_scan)) => visitor.visit_scan_mut(store_scan),
            Some(Algebra::Unary { alg, input: _ }) => match alg {
                UnaryAlgebra::Filter(filter) => visitor.visit_filter_mut(filter),
                UnaryAlgebra::Project(project) => visitor.visit_project_mut(project),
                UnaryAlgebra::Window(window) => visitor.visit_window_mut(window),
                UnaryAlgebra::Aggregate(aggregate) => visitor.visit_aggregate_mut(aggregate),
            },
            Some(Algebra::Binary {
                alg: _,
                left: _,
                right: _,
            }) => todo!(),
            None => return Err(ASTError::ParsingError(format!("Invalid index {}", index)).into()),
        }
    }

    pub fn fold<F: AlgebraFolder>(&self, folder: &mut F) -> Result<F::Output, F::Error> {
        if let Some(root) = self.tree.get_root() {
            self.fold_algebra(*root, folder)
        } else {
            Err(ASTError::ParsingError(String::from("No root node set for algebra tree")).into())
        }
    }

    fn fold_algebra<F: AlgebraFolder>(
        &self,
        index: Ref,
        folder: &mut F,
    ) -> Result<F::Output, F::Error> {
        if let Some(alg) = self.tree.get(index) {
            match alg {
                // Root node
                Algebra::Print { print, input } => {
                    let inner = self.fold_algebra(*input, folder)?;
                    folder.fold_print(print, inner)
                }
                // Tree node
                Algebra::Unary { alg, input } => {
                    let inner = self.fold_algebra(*input, folder)?;
                    match alg {
                        UnaryAlgebra::Filter(filter) => folder.fold_filter(filter, inner),
                        UnaryAlgebra::Project(project) => folder.fold_project(project, inner),
                        UnaryAlgebra::Window(window) => folder.fold_window(window, inner),
                        UnaryAlgebra::Aggregate(aggregate) => {
                            folder.fold_aggregate(aggregate, inner)
                        }
                    }
                }
                // Tree node
                Algebra::Binary { alg, left, right } => {
                    let _inner_left = self.fold_algebra(*left, folder)?;
                    let _inner_right = self.fold_algebra(*right, folder)?;
                    match alg {
                        _ => todo!(),
                    }
                }
                // Leaf node
                Algebra::Scan(scan) => folder.fold_scan(scan),
            }
        } else {
            Err(ASTError::ParsingError(format!("Invalid index {}", index)).into())
        }
    }
}
