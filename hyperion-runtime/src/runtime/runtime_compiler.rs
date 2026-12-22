use hyperion_lang::{
    algebra::{Aggregate, Filter, Print, Project, Scan, Window, window::TimeUnit},
    folder::AlgebraFolder,
};
use hyperion_value::Timestamp;

use crate::{
    config::trigger::{
        ContiniousTrigger, CountTrigger,
        TriggerType::{self},
        WindowTrigger,
    },
    runtime::engine::EngineError,
};

/// The Runtime compiler.
///
/// Implements the [`AlgebraFolder`] trait to extract runtime components from the [`LogicalPlan`], generating the [`RuntimeAlgebra`].
pub struct RuntimeCompiler;

pub struct RuntimeAlgebra {
    // Windowing trigger
    pub trigger_type: TriggerType,
}

impl AlgebraFolder for RuntimeCompiler {
    type Output = RuntimeAlgebra;
    type Error = EngineError;

    fn fold_scan(&mut self, _scan: &Scan) -> Result<Self::Output, Self::Error> {
        Ok(RuntimeAlgebra {
            trigger_type: TriggerType::ContiniousTrigger(ContiniousTrigger {}),
        })
    }

    fn fold_print(
        &mut self,
        _print: &Print,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        Ok(input)
    }

    fn fold_project(
        &mut self,
        _project: &Project,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        Ok(input)
    }

    fn fold_filter(
        &mut self,
        _filter: &Filter,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        Ok(input)
    }

    fn fold_window(
        &mut self,
        window: &Window,
        mut input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        // Extract the type of trigger needed based on the windowing operation
        let trigger = match window {
            Window::CountWindow { size, column: _ } => {
                TriggerType::CountTrigger(CountTrigger::new(size.as_i64() as usize))
            }
            Window::TumbleWindow {
                column: _,
                size,
                unit,
            } => {
                let size = match unit {
                    TimeUnit::Seconds => size.as_i64(),
                    TimeUnit::Minutes => size.as_i64() * 60,
                    TimeUnit::Hours => size.as_i64() * 60 * 60,
                };
                let lower = Timestamp::now();
                let mut upper = Timestamp::now();
                upper.delay(size);
                TriggerType::TumbleWindowTrigger(WindowTrigger {
                    size: size,
                    lower,
                    upper,
                })
            }
        };
        input.trigger_type = trigger;
        Ok(input)
    }

    fn fold_aggregate(
        &mut self,
        _aggregate: &Aggregate,
        input: Self::Output,
    ) -> Result<Self::Output, Self::Error> {
        Ok(input)
    }
}
