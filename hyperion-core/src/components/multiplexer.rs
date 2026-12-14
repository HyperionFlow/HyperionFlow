use hyperion_value::Timestamp;
use thiserror::Error;
use tracing::{error, info, trace};

use crate::{
    components::{
        comm::{receiver::Receiver, sender::Sender},
        component::{Component, ComponentContext, DefaultComponentContext},
        store::error,
    },
    message::event::{EventMessage, RecordEventMessage},
};

pub struct EventTickMultiplexer<TR, ER, S, Ctx: ComponentContext = DefaultComponentContext> {
    tick_receiver: TR,
    event_receiver: ER,
    sender: S,
    ctx: Ctx,
}

impl<TR, ER, S> EventTickMultiplexer<TR, ER, S>
where
    TR: Receiver<Timestamp>,
    ER: Receiver<Vec<RecordEventMessage>>,
    S: Sender<Vec<EventMessage>>,
{
    pub fn new(tick_receiver: TR, event_receiver: ER, sender: S) -> Self {
        Self {
            tick_receiver,
            event_receiver,
            sender,
            ctx: DefaultComponentContext::default(),
        }
    }
}

#[derive(Debug, Error)]
pub enum MutliplexerError {
    #[error("{0}")]
    Custom(String),
}

impl<TR, ER, S> Component for EventTickMultiplexer<TR, ER, S>
where
    TR: Receiver<Timestamp>,
    ER: Receiver<Vec<RecordEventMessage>>,
    S: Sender<Vec<EventMessage>>,
{
    type Output = ();
    type Error = MutliplexerError;

    fn main_loop(&mut self) -> Result<Self::Output, Self::Error> {
        loop {
            if self.ctx.is_shutdown() {
                info!("Shutting down");
                break;
            }

            match self.tick_receiver.receive_all() {
                Ok(ticks) => {
                    let events: Vec<_> = ticks.into_iter().map(|t| EventMessage::Tick(t)).collect();
                    match self.sender.send(events) {
                        Err(e) => {
                            error!(error = %e);
                            break;
                        }
                        _ => (),
                    }
                }
                Err(e) => {
                    error!(error = %e);
                    break;
                }
            };

            match self.event_receiver.receive_all() {
                Ok(records) => {
                    let events: Vec<_> = records
                        .into_iter()
                        .flatten()
                        .map(|r| EventMessage::Record(r))
                        .collect();
                    match self.sender.send(events) {
                        Err(e) => {
                            error!(error = %e);
                            break;
                        }
                        _ => (),
                    }
                }
                Err(e) => {
                    error!(error = %e);
                    break;
                }
            };
        }

        trace!("Exiting multiplexer");

        Ok(())
    }
}
