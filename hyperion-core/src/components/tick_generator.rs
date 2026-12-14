use std::{thread::sleep, time::Duration};

use hyperion_value::Timestamp;
use thiserror::Error;

use crate::{
    components::{comm::sender::Sender, component::Component},
    message::event::EventMessage,
};

pub struct TickGeneratorComponent<S> {
    senders: Vec<S>,
}

impl<S> TickGeneratorComponent<S>
where
    S: Sender<Timestamp>,
{
    pub fn new(senders: Vec<S>) -> Self {
        Self { senders }
    }
}

#[derive(Debug, Error)]
pub enum TickGeneratorError {
    #[error("{0}")]
    Error(String),
}

impl<S> Component for TickGeneratorComponent<S>
where
    S: Sender<Timestamp>,
{
    type Output = ();
    type Error = TickGeneratorError;

    fn main_loop(&mut self) -> Result<Self::Output, Self::Error> {
        loop {
            let current = Timestamp::now();
            for s in self.senders.iter() {
                s.send(current);
            }
            sleep(Duration::from_nanos(100));
        }
    }
}
