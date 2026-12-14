use hyperion_core::{
    components::{component::Component, multiplexer::EventTickMultiplexer},
    message::event::{EventMessage, RecordEventMessage},
};
use hyperion_value::Timestamp;

use crate::{
    config::comm::{ChannelReceiver, ChannelSender},
    runtime::{
        engine::EngineError,
        runnable::{Runnable, ToRunnable},
    },
};

pub type RuntimeEventTickMultiplexer = EventTickMultiplexer<
    ChannelReceiver<Timestamp>,
    ChannelReceiver<Vec<RecordEventMessage>>,
    ChannelSender<Vec<EventMessage>>,
>;

impl Runnable for RuntimeEventTickMultiplexer {
    type Output = Result<(), EngineError>;

    fn run(&mut self) -> Self::Output {
        self.main_loop()?;
        Ok(())
    }
}

impl ToRunnable for RuntimeEventTickMultiplexer {
    fn to_runnable(self) -> Box<dyn Runnable<Output = Self::Output>> {
        let runnable: Box<dyn Runnable<Output = Self::Output>> = Box::new(self);
        runnable
    }
}
