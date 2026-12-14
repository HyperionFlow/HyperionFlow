use hyperion_value::Timestamp;
use thiserror::Error;
use tracing::{error, trace};

use crate::{
    components::{
        comm::duplex::DuplexChannel,
        component::{Component, ComponentContext, DefaultComponentContext},
        log::checkpoint::Checkpoint,
    },
    message::{control_message::ControlMessage, data::DataMessage, event::RecordEventMessage},
    serializer::Serializer,
};
use crate::{
    components::{event::producer::EventProducer, store::reader::StoreReader},
    message::read::ReadMessage,
};

#[derive(Debug, Error)]
pub enum SinkError {}

pub struct Sink<C, R, S, EP, Ctx: ComponentContext = DefaultComponentContext>
where
    C: DuplexChannel<ControlMessage, Vec<RecordEventMessage>>,
    R: StoreReader,
    S: Serializer,
    EP: EventProducer,
{
    channel: C,
    reader: R,
    serializer: S,
    producer: EP,
    checkpoint: Checkpoint,
    ctx: Ctx,
}

impl<C, R, S, EP> Sink<C, R, S, EP>
where
    C: DuplexChannel<ControlMessage, Vec<RecordEventMessage>>,
    R: StoreReader,
    S: Serializer,
    EP: EventProducer,
{
    pub fn new(
        channel: C,
        reader: R,
        serializer: S,
        producer: EP,
        checkpoint: Checkpoint,
    ) -> Result<Self, ()> {
        Ok(Sink {
            channel,
            reader,
            serializer,
            producer,
            checkpoint,
            ctx: DefaultComponentContext::default(),
        })
    }
}

impl<C, R, S, EP> Component for Sink<C, R, S, EP>
where
    C: DuplexChannel<ControlMessage, Vec<RecordEventMessage>>,
    R: StoreReader,
    S: Serializer,
    EP: EventProducer,
{
    type Output = ();

    type Error = SinkError;

    /// Loop has the following flow structure:
    /// Receive all event messages
    ///       |
    ///       V
    /// Next iteration
    fn main_loop(&mut self) -> Result<Self::Output, Self::Error> {
        trace!("Starting");

        let mut latest = Timestamp::empty();

        loop {
            if self.ctx.is_shutdown() {
                trace!("Shutting down");
                break;
            }

            trace!(
                "Receiving record event messages from task. Current message queue {}",
                self.channel.current_receiving_queue()
            );
            let res = self.channel.receive();
            let events = match res {
                Ok(events) => events,
                Err(e) => {
                    error!(error = %e, "Error receiving event messages");
                    trace!(
                        "Sending control message to task. Current message queue {}",
                        self.channel.current_sending_queue()
                    );
                    if let Err(e) = self.channel.send(ControlMessage::NACK) {
                        error!(error = %e, "Error sending control message");
                        break;
                    }
                    break;
                }
            };

            if let Some(event) = events.last() {
                if let Err(e) = self.checkpoint.stage_checkpoint(&event.position) {
                    error!(error = %e, "Error staging checkpoint file");
                }
            }

            let m = ReadMessage {
                time: latest.clone(),
            };
            let res = self.reader.read(m);
            let data = match res {
                Ok(data) => data,
                Err(e) => {
                    error!(error = %e, "Read error");
                    break;
                }
            };

            let data: Vec<DataMessage> = data.into_iter().filter(|d| !d.value.is_null()).collect();

            if let Err(e) = self.checkpoint.write_checkpoint() {
                error!(error = %e, "Error writing checkpoint file");
            }

            if data.is_empty() {
                trace!("No data");
                self.channel.send(ControlMessage::ACK);
                continue;
            }

            latest = data.last().unwrap().time;

            let ser: Vec<Vec<_>> = data
                .into_iter()
                .map(|d| self.serializer.serialize(d.value).unwrap())
                .collect();

            trace!("Pushing {} records", ser.len());
            if let Err(e) = self.producer.push(ser) {
                error!(error = %e, "Error pushing data to external source");
                break;
            }

            trace!(
                "Sending control message to task. Current message queue {}",
                self.channel.current_sending_queue()
            );
            let res = self.channel.send(ControlMessage::ACK);
            if let Err(e) = res {
                error!(error = %e, "Error sending control message");
                break;
            }

            //self.producer.commit();
        }

        Ok(())
    }
}
