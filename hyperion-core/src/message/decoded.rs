use hyperion_value::{Bytes, Timestamp, Value};

use crate::message::{data::DataMessage, event::RecordEventMessage, position::Position};

/// The decoded message.
/// Defines the parsed data consumed from an external event source.
#[derive(Debug)]
pub struct DecodedMessage {
    pub key: Option<Bytes>,
    pub value: Value,
    pub position: Position,
    pub ingestion_time: Timestamp,
}

impl DecodedMessage {
    /// Split the decoded message into a data message and an event message
    pub fn split(self) -> (DataMessage, RecordEventMessage) {
        (
            DataMessage {
                key: self.key.clone(),
                value: self.value,
                time: self.ingestion_time,
            },
            RecordEventMessage {
                key: self.key,
                position: self.position,
                ingestion_time: self.ingestion_time,
            },
        )
    }
}
