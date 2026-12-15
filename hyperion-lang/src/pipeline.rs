use std::{collections::VecDeque, vec};

use hyperion_value::Integer;
use pest::{Parser, iterators::Pair};

use crate::{
    algebra::{
        Aggregate, Algebra, Filter, Print, Project, Scan, Window,
        algebra::UnaryAlgebra,
        print::{CypherPrint, MQLPrint, SQLPrint},
        scan::{CypherScan, MQLScan, SQLScan},
        window::TimeUnit,
    },
    algebra_ast::LogicalPlan,
    ast::FromPair,
    error::ASTError,
    expression::{Identifier, escape::StoreIdentifier, expression::FieldReference},
    parser::{LangParser, Rule},
};

#[derive(Debug, Clone)]
pub struct PipelineAST {
    pub scan: Scan,
    pub stages: Vec<Operator>,
    pub print: Print,
}

#[derive(Debug, Clone)]
pub enum Operator {
    Scan(Scan),
    Print(Print),
    Filter(Filter),
    Project(Project),
    Aggregate(Aggregate),
    Window(Window),
    Block(VecDeque<Operator>),
}

#[derive(Debug)]
pub struct StageAST {
    pub input: Scan,
    pub operator: Operator,
    pub output: Print,
}

impl<'i> FromPair<'i> for Operator {
    fn from_pair(pair: Pair<'i, Rule>) -> Result<Self, ASTError> {
        let operator = match pair.as_rule() {
            Rule::filter => Operator::Filter(Filter::from_pair(pair)?),
            Rule::project => Operator::Project(Project::from_pair(pair)?),
            Rule::count_window => {
                let mut inner = pair.into_inner();
                let size = inner.next().unwrap().as_str().replace("size=", "");
                let size = Integer::from(size.parse::<i64>().unwrap());
                Operator::Window(Window::CountWindow { column: None, size })
            }
            Rule::tumble_window => {
                let mut inner = pair.into_inner();
                let column = inner.next().unwrap();
                let size = inner.next().unwrap().as_str();
                let unit = inner.next().unwrap();
                let size = Integer::from(size.parse::<i64>().unwrap());
                Operator::Window(Window::TumbleWindow {
                    column: Some(FieldReference::from_pair(column)?),
                    size,
                    unit: TimeUnit::from_pair(unit)?,
                })
            }
            Rule::aggregate => Operator::Aggregate(Aggregate::from_pair(pair)?),
            //let block_inner = pair.into_inner();
            //let mut vec = VecDeque::new();
            //for block_operator_pair in block_inner.into_iter() {
            //    let block_operator = Operator::from_pair(block_operator_pair)?;
            //    vec.push_back(block_operator);
            //}

            //Operator::Block(vec)
            Rule::algebra_block => todo!(),
            _ => {
                return Err(ASTError::UnexpectedRule {
                    expected: vec![Rule::filter, Rule::project, Rule::window, Rule::aggregate],
                    found: pair.as_rule(),
                    input: pair.to_string(),
                });
            }
        };

        Ok(operator)
    }
}

impl PipelineAST {
    /// Parse pipeline query into [`PipelineAST`]
    pub fn parse(pipeline: &str) -> Result<Self, ASTError> {
        let pipeline = LangParser::parse(Rule::query, pipeline)
            .map_err(|e| ASTError::ParsingError(e.to_string()))?;

        let query = pipeline.into_iter().next().unwrap();
        let algebra_query = query
            .into_inner()
            .into_iter()
            .find(|p| p.as_rule() == Rule::algebra)
            .ok_or(ASTError::MissingRule(Rule::algebra))?;

        let mut inner = algebra_query.into_inner();

        let from = inner.next().ok_or(ASTError::MissingRule(Rule::from))?;
        let scan = Scan::from_pair(from)?;

        let into = inner.next_back().ok_or(ASTError::MissingRule(Rule::into))?;
        let print = Print::from_pair(into)?;

        let stages = inner
            .map(|p| {
                let p = p.into_inner().next().unwrap();
                Operator::from_pair(p).unwrap()
            })
            .collect();

        Ok(Self {
            stages,
            scan,
            print,
        })
    }

    /// Parse the pipeline query into a logical plan
    pub fn plan(self) -> LogicalPlan {
        let mut plan = LogicalPlan::default();

        let mut current = plan.tree.add(Algebra::Scan(self.scan));

        for operator in self.stages.into_iter() {
            let alg = match operator {
                Operator::Filter(filter) => Algebra::Unary {
                    alg: UnaryAlgebra::Filter(filter),
                    input: current,
                },
                Operator::Project(project) => Algebra::Unary {
                    alg: UnaryAlgebra::Project(project),
                    input: current,
                },
                Operator::Aggregate(aggregate) => Algebra::Unary {
                    alg: UnaryAlgebra::Aggregate(aggregate),
                    input: current,
                },
                Operator::Window(window) => Algebra::Unary {
                    alg: UnaryAlgebra::Window(window),
                    input: current,
                },
                _ => continue,
            };

            current = plan.tree.add(alg);
        }

        let root_ref = plan.tree.add(Algebra::Print {
            print: self.print,
            input: current,
        });

        plan.tree.set_root(root_ref);

        plan
    }

    // This is part of later possible extension where a query needs multiple logical plans
    #[doc(hidden)]
    #[allow(dead_code)]
    fn lower(self) -> ParsedPipelineAST {
        let mut stages = Vec::new();
        let stages_amount = self.stages.len();
        if stages_amount == 0 {
            return ParsedPipelineAST { stages };
        }

        let input_identifier = self.scan.get_store_identifier();
        let output_identifier = self.print.get_store_identifier();

        for (i, stage) in self.stages.into_iter().enumerate() {
            let scan = if i == 0 {
                self.scan.clone()
            } else {
                match input_identifier {
                    StoreIdentifier::SQL => Scan::SQLScan(SQLScan {
                        table: format!("table_{}", i - 1),
                    }),
                    StoreIdentifier::MQL => Scan::MQLScan(MQLScan {
                        collection: format!("collection_{}", i - 1),
                    }),
                    StoreIdentifier::CYPHER => Scan::CypherScan(CypherScan {}),
                }
            };

            let print = if i == stages_amount - 1 {
                self.print.clone()
            } else {
                match output_identifier {
                    StoreIdentifier::SQL => Print::SQLPrint(SQLPrint {
                        table: format!("table_{i}"),
                    }),
                    StoreIdentifier::MQL => Print::MQLPrint(MQLPrint {
                        collection: format!("collection_{i}",),
                    }),
                    StoreIdentifier::CYPHER => Print::CypherPrint(CypherPrint {}),
                }
            };

            let s = StageAST {
                input: scan,
                operator: stage,
                output: print,
            };
            stages.push(s);
        }

        ParsedPipelineAST { stages }
    }
}
// This is part of later possible extension where a query needs multiple logical plans
#[doc(hidden)]
#[allow(dead_code)]
#[derive(Debug)]
pub struct ParsedPipelineAST {
    stages: Vec<StageAST>,
}
