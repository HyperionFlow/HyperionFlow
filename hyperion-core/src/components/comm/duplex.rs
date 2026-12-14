use thiserror::Error;

#[derive(Debug, Error)]
pub enum DuplexError {
    #[error("{0}")]
    SenderError(String),
    #[error("{0}")]
    ReceiverError(String),
}

pub trait DuplexChannel<Send, Recv> {
    fn current_sending_queue(&self) -> usize;
    fn current_receiving_queue(&self) -> usize;

    fn send(&self, item: Send) -> Result<(), DuplexError>;
    fn send_all(&self, items: Vec<Send>) -> Result<(), DuplexError>;

    fn receive(&self) -> Result<Recv, DuplexError>;
    fn receive_all(&self) -> Result<Vec<Recv>, DuplexError>;
    fn flush_receiver(&self) -> Result<(), DuplexError>;
}
