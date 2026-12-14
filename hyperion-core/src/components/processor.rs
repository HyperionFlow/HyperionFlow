use tracing::{error, trace};

use crate::{
    components::{
        comm::duplex::DuplexChannel,
        component::{Component, ComponentContext, DefaultComponentContext},
        store::{error::StoreError, processor::StoreProcessor},
    },
    message::{control_message::ControlMessage, process::ProcessMessage},
};

pub struct ProcessorComponent<P, C, Ctx: ComponentContext = DefaultComponentContext> {
    processor: P,
    channel: C,
    ctx: Ctx,
}

impl<P, C> ProcessorComponent<P, C>
where
    P: StoreProcessor,
    C: DuplexChannel<ControlMessage, ProcessMessage>,
{
    pub fn new(processor: P, channel: C) -> Self {
        Self {
            channel,
            processor,
            ctx: DefaultComponentContext::default(),
        }
    }
}

impl<P, C> Component for ProcessorComponent<P, C>
where
    P: StoreProcessor,
    C: DuplexChannel<ControlMessage, ProcessMessage>,
{
    type Output = ();

    type Error = StoreError;

    fn main_loop(&mut self) -> Result<Self::Output, Self::Error> {
        loop {
            trace!(
                "Receiving process message from task. Current message queue {}",
                self.channel.current_receiving_queue()
            );
            let message = match self.channel.receive() {
                Ok(message) => message,
                Err(e) => {
                    error!(error = %e, "Error receiving process message");
                    break;
                }
            };

            trace!(action = ?message, "Triggering processor");
            trace!(
                "Sending control message to task. Current message queue {}",
                self.channel.current_sending_queue()
            );
            if let Err(e) = self.processor.process(message) {
                error!(error = %e, "Error while executing task operation");
                self.channel.send(ControlMessage::NACK);
            } else {
                self.channel.send(ControlMessage::ACK);
            }
        }

        trace!("Exiting processor");

        Ok(())
    }
}
