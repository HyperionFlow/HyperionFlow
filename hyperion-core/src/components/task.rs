use thiserror::Error;
use tracing::{debug, error, info, trace};

use crate::{
    components::{
        comm::duplex::DuplexChannel,
        component::{Component, ComponentContext, DefaultComponentContext},
        log::checkpoint::{Checkpoint, CheckpointError},
        trigger::{Trigger, TriggerAction},
    },
    message::{
        control_message::ControlMessage,
        event::{EventMessage, RecordEventMessage},
        process::ProcessMessage,
    },
};

#[derive(Debug, Error)]
pub enum TaskError {
    #[error("Error loading checkpoint ({0})")]
    LoadCheckpointError(#[from] CheckpointError),
}

pub struct Task<TGT, SRC, PRC, T, Ctx: ComponentContext = DefaultComponentContext> {
    target_channel: TGT,
    source_channel: SRC,
    processor_channel: PRC,
    trigger: T,
    checkpoint: Checkpoint,
    ctx: Ctx,
}

impl<TGT, SRC, PRC, T> Task<TGT, SRC, PRC, T>
where
    TGT: DuplexChannel<Vec<RecordEventMessage>, ControlMessage>,
    SRC: DuplexChannel<ControlMessage, Vec<EventMessage>>,
    PRC: DuplexChannel<ProcessMessage, ControlMessage>,
    T: Trigger,
{
    pub fn new(
        target_channel: TGT,
        source_channel: SRC,
        processor_channel: PRC,
        trigger: T,
        checkpoint: Checkpoint,
    ) -> Result<Self, ()> {
        Ok(Task {
            target_channel,
            source_channel,
            processor_channel,
            trigger,
            checkpoint,
            ctx: DefaultComponentContext::default(),
        })
    }
}

impl<TGT, SRC, PRC, T> Component for Task<TGT, SRC, PRC, T>
where
    TGT: DuplexChannel<Vec<RecordEventMessage>, ControlMessage>,
    SRC: DuplexChannel<ControlMessage, Vec<EventMessage>>,
    PRC: DuplexChannel<ProcessMessage, ControlMessage>,
    T: Trigger,
{
    type Output = ();
    type Error = TaskError;

    /// Loop has the following flow structure:
    /// Receive all event messages
    ///       |
    ///       V
    /// Check trigger action -> Fire -> Process, write checkpoint, Reset trigger -> Send event to target -> Receive control from target
    ///       |
    ///    Continue
    ///       |
    ///       V
    /// Send control message to source
    ///       |
    ///       V
    /// Next iteration
    fn main_loop(&mut self) -> Result<Self::Output, Self::Error> {
        trace!("Setting up task");

        trace!("Loading latest checkpoint");
        let mut position = match self.checkpoint.exists() {
            true => match self.checkpoint.load_checkpoint() {
                Ok(position) => {
                    trace!("Checkpoint found. {position:?}");
                    Some(position)
                }
                Err(e) => {
                    error!(error = %e, "Unable to load latest checkpoint");
                    return Err(TaskError::LoadCheckpointError(e));
                }
            },
            false => None,
        };

        let mut latest_event = None;

        trace!("Starting event loop");
        loop {
            let mut is_event = false;

            if self.ctx.is_shutdown() {
                info!("Shutting down");
                break;
            }

            trace!(
                "Receiving event message from source. Current message queue {}",
                self.source_channel.current_receiving_queue()
            );
            let res = self
                .source_channel
                .receive_all()
                .map(|inner| inner.into_iter().flatten().collect::<Vec<EventMessage>>());

            trace!("Finished receiving event message from source");
            let events = match res {
                Ok(events) => events,
                Err(e) => {
                    error!(error = %e, "Error receiving event messages");
                    if let Err(e) = self.source_channel.send(ControlMessage::NACK) {
                        error!(error = %e, "Error sending control message");
                    }
                    break;
                }
            };

            for event in events {
                let res = match event {
                    EventMessage::Record(record_event_message) => {
                        latest_event = Some(record_event_message.clone());
                        position = Some(record_event_message.position.clone());
                        is_event = true;
                        self.trigger
                            .on_event(record_event_message.as_event_record())
                    }
                    EventMessage::Tick(timestamp) => self.trigger.on_processing_time(timestamp),
                };
                if let Err(e) = res {
                    error!(error = %e, "Error during event handling");
                    break;
                }

                let action = res.unwrap();

                if let TriggerAction::Fire(m) = action {
                    debug!(action = ?m, "Triggering processor");
                    if let Some(position) = position.as_ref() {
                        if let Err(e) = self.checkpoint.stage_checkpoint(position) {
                            error!(error = %e, "Error staging task checkpoint file");
                        }
                    }

                    trace!(
                        "Sending process message to processor. Current message queue {}",
                        self.processor_channel.current_sending_queue()
                    );
                    if let Err(e) = self.processor_channel.send(m) {
                        error!(error = %e, "Error sending processing message to processor");
                        break;
                    }
                    trace!(
                        "Receiving control message from processor. Current message queue {}",
                        self.processor_channel.current_receiving_queue()
                    );
                    if let Err(e) = self.processor_channel.receive() {
                        error!(error = %e, "Error receiving control message from processor");
                        break;
                    }

                    if position.is_some() {
                        if let Err(e) = self.checkpoint.write_checkpoint() {
                            error!(error = %e, "Error writing task checkpoint file");
                        }
                    }

                    self.trigger.reset();

                    if let Some(event) = latest_event.clone() {
                        trace!(
                            "Sending event message to sink. Current message queue {}",
                            self.target_channel.current_sending_queue()
                        );
                        if let Err(e) = self.target_channel.send(vec![event]) {
                            error!(error = %e, "Error while sending event message");
                            break;
                        }
                        trace!("Finished sending event message to target");

                        trace!(
                            "Receiving control message from sink. Current message queue {}",
                            self.target_channel.current_receiving_queue()
                        );
                        let res = self.target_channel.receive();
                        trace!(control = ?res)
                    }
                }
            }

            trace!(
                "Sending control message to source. Current message queue {}",
                self.source_channel.current_sending_queue()
            );
            if is_event {
                if let Err(e) = self.source_channel.send(ControlMessage::ACK) {
                    error!(error = %e, "Error sending control message");
                    break;
                }
            }
            trace!("Finished sending control message to source");
        }

        Ok(())
    }
}
