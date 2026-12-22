use hyperion_core::{
    components::{component::Component, sink::Sink},
    message::{control_message::ControlMessage, event::RecordEventMessage},
};

use crate::{
    config::{
        comm::DuplexSyncChannel, producer::Producer, reader::Reader, serializer::SerializerType,
    },
    runtime::{
        engine::EngineError,
        runnable::{Runnable, ToRunnable},
    },
};

pub type RuntimeSink = Sink<
    DuplexSyncChannel<ControlMessage, Vec<RecordEventMessage>>,
    Reader,
    SerializerType,
    Producer,
>;

impl Runnable for RuntimeSink {
    type Output = Result<(), EngineError>;

    fn run(&mut self) -> Self::Output {
        self.main_loop()?;
        Ok(())
    }
}

impl ToRunnable for RuntimeSink {
    fn to_runnable(self) -> Box<dyn Runnable<Output = Self::Output>> {
        let runnable: Box<dyn Runnable<Output = Self::Output>> = Box::new(self);
        runnable
    }
}
