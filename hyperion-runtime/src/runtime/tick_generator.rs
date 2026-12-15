use hyperion_core::components::{
    component::Component, tick_generator::TimestampGeneratorComponent,
};
use hyperion_value::Timestamp;

use crate::{
    config::comm::ChannelSender,
    runtime::{
        engine::EngineError,
        runnable::{Runnable, ToRunnable},
    },
};

pub type RuntimeTickGenerator = TimestampGeneratorComponent<ChannelSender<Timestamp>>;

impl Runnable for RuntimeTickGenerator {
    type Output = Result<(), EngineError>;

    fn run(&mut self) -> Self::Output {
        self.main_loop()?;
        Ok(())
    }
}

impl ToRunnable for RuntimeTickGenerator {
    fn to_runnable(self) -> Box<dyn Runnable<Output = Self::Output>> {
        let runnable: Box<dyn Runnable<Output = Self::Output>> = Box::new(self);
        runnable
    }
}
