use hyperion_value::{Bytes, Timestamp};

use crate::message::{event_record::EventRecord, position::Position};

#[derive(Debug)]
pub enum EventMessage {
    Record(RecordEventMessage),
    Tick(Timestamp),
}

#[derive(Debug, Clone)]
pub struct RecordEventMessage {
    pub key: Option<Bytes>,
    pub ingestion_time: Timestamp,
    pub position: Position,
}

impl RecordEventMessage {
    pub fn as_event_record<'event>(&'event self) -> EventRecord<'event> {
        EventRecord {
            key: &self.key,
            ingestion_time: &self.ingestion_time,
        }
    }
}
