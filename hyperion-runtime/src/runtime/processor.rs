use hyperion_core::{
    components::{
        component::Component, processor::ProcessorComponent, store::processor::StoreProcessor,
    },
    message::{control_message::ControlMessage, process::ProcessMessage},
};

use crate::{
    config::comm::DuplexSyncChannel,
    runtime::{
        engine::EngineError,
        runnable::{Runnable, ToRunnable},
    },
};

pub type RuntimeProcessor<P> =
    ProcessorComponent<P, DuplexSyncChannel<ControlMessage, ProcessMessage>>;

impl<P> Runnable for RuntimeProcessor<P>
where
    P: StoreProcessor + Send + 'static,
{
    type Output = Result<(), EngineError>;

    fn run(&mut self) -> Self::Output {
        self.main_loop()?;
        Ok(())
    }
}

impl<P> ToRunnable for RuntimeProcessor<P>
where
    P: StoreProcessor + Send + 'static,
{
    fn to_runnable(self) -> Box<dyn Runnable<Output = Self::Output>> {
        let runnable: Box<dyn Runnable<Output = <Self as Runnable>::Output>> = Box::new(self);
        runnable
    }
}
