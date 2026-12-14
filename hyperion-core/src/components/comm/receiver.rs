use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReceiverError {
    #[error("{0}")]
    Custom(String),
    #[error("{0}")]
    TimeoutError(String),
}

pub trait Receiver<T> {
    fn current_queue_buffer(&self) -> usize;
    fn receive(&self) -> Result<T, ReceiverError>;
    fn receive_all(&self) -> Result<Vec<T>, ReceiverError>;
    fn flush(&mut self);
}
