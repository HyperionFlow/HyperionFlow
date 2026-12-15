use std::{thread::sleep, time::Duration};

use hyperion_value::Timestamp;
use thiserror::Error;

use crate::components::{comm::sender::Sender, component::Component};

pub struct TimestampGeneratorComponent<S> {
    senders: Vec<S>,
    sleep_time: Duration,
}

impl<S> TimestampGeneratorComponent<S>
where
    S: Sender<Timestamp>,
{
    pub fn new(senders: Vec<S>, sleep_time: Duration) -> Self {
        Self {
            senders,
            sleep_time,
        }
    }
}

#[derive(Debug, Error)]
pub enum TickGeneratorError {
    #[error("{0}")]
    Error(String),
}

impl<S> Component for TimestampGeneratorComponent<S>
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
            sleep(self.sleep_time);
        }
    }
}
