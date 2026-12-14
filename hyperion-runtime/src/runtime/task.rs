use std::sync::{Arc, atomic::AtomicBool};

use hyperion_core::{
    components::{component::Component, task::Task},
    message::{
        control_message::ControlMessage,
        event::{EventMessage, RecordEventMessage},
        process::ProcessMessage,
    },
};
use tracing::Event;

use crate::{
    config::{comm::DuplexSyncChannel, trigger::TriggerType},
    runtime::{
        engine::EngineError,
        runnable::{Runnable, ToRunnable},
    },
};

pub type RuntimeTask = Task<
    DuplexSyncChannel<Vec<RecordEventMessage>, ControlMessage>,
    DuplexSyncChannel<ControlMessage, Vec<EventMessage>>,
    DuplexSyncChannel<ProcessMessage, ControlMessage>,
    TriggerType,
>;

impl Runnable for RuntimeTask {
    type Output = Result<(), EngineError>;

    fn run(&mut self) -> Self::Output {
        self.main_loop()?;
        Ok(())
    }
}

impl ToRunnable for RuntimeTask {
    fn to_runnable(self) -> Box<dyn Runnable<Output = Self::Output>> {
        let runnable: Box<dyn Runnable<Output = Self::Output>> = Box::new(self);
        runnable
    }
}
