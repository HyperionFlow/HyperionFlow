use thiserror::Error;

#[derive(Debug, Error)]
pub enum SenderError {
    #[error("{0}")]
    Custom(String),
}

pub trait Sender<T> {
    fn current_queue_buffer(&self) -> usize;
    fn send(&self, m: T) -> Result<(), SenderError>;
}
