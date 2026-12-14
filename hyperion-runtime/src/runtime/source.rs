use hyperion_core::{
    batch::Batch,
    components::{component::Component, source::Source},
    message::{control_message::ControlMessage, event::RecordEventMessage},
};

use crate::{
    config::{comm::DuplexSyncChannel, consumer::Consumer, deserializer::DeserializerType},
    runtime::{
        engine::EngineError,
        runnable::{Runnable, ToRunnable},
    },
};

pub type RuntimeSource = Source<
    Consumer,
    DeserializerType,
    DuplexSyncChannel<Batch, ControlMessage>,
    DuplexSyncChannel<Vec<RecordEventMessage>, ControlMessage>,
>;

impl Runnable for RuntimeSource {
    type Output = Result<(), EngineError>;

    fn run(&mut self) -> Self::Output {
        self.main_loop()?;
        Ok(())
    }
}

impl ToRunnable for RuntimeSource {
    fn to_runnable(self) -> Box<dyn Runnable<Output = Self::Output>> {
        let runnable: Box<dyn Runnable<Output = Self::Output>> = Box::new(self);
        runnable
    }
}
