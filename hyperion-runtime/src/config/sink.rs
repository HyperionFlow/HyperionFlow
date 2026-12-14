use hyperion_core::message::control_message::ControlMessage;
use hyperion_core::message::event::RecordEventMessage;
use hyperion_core::schema::Schema;
use hyperion_core::{components::log::checkpoint::Checkpoint, validatable::Validatable};
use serde::Deserialize;

#[cfg(feature = "cypher")]
use hyperion_cypher::reader::Neo4jReader;
#[cfg(feature = "kafka")]
use hyperion_kafka::producer::KafkaProducer;
#[cfg(feature = "mql")]
use hyperion_mql::reader::MongoDBReader;
#[cfg(feature = "sql")]
use hyperion_sql::stores::postgres::reader::PostgreSQLReader;

use crate::config::comm::DuplexSyncChannel;
use crate::config::producer::Producer;
use crate::runtime::engine::BuildContext;
use crate::runtime::runnable::{Runnable, ToRunnable};
use crate::{
    config::{
        producer::ProducerConfig,
        reader::{Reader, ReaderConfig},
        serializer::SerializerType,
    },
    runtime::{engine::EngineError, sink::RuntimeSink},
};

#[derive(Debug, Deserialize)]
pub struct SinkConfig {
    pub name: String,
    pub schema: Schema,
    pub producer: ProducerConfig,
    pub reader: ReaderConfig,
    pub serializer: SerializerType,
}

impl Validatable for SinkConfig {
    fn validate(&self) -> Result<(), hyperion_core::validatable::ValidationError> {
        Self::field_string_empty("name", &self.name)?;
        self.producer.validate()?;
        self.reader.validate()?;
        self.serializer.validate()?;
        Ok(())
    }
}

impl SinkConfig {
    pub fn build(
        self,
        build_context: &BuildContext<'_>,
        channel: DuplexSyncChannel<ControlMessage, Vec<RecordEventMessage>>,
    ) -> Result<Vec<(String, Box<dyn Runnable<Output = Result<(), EngineError>>>)>, EngineError>
    {
        let reader = match self.reader {
            #[cfg(feature = "sql")]
            ReaderConfig::Postgres(config) => Reader::Postgres(
                PostgreSQLReader::connect(config, &self.schema)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?,
            ),
            #[cfg(feature = "mql")]
            ReaderConfig::Mongodb(config) => Reader::Mongodb(
                MongoDBReader::connect(config, &self.schema)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?,
            ),
            #[cfg(feature = "cypher")]
            ReaderConfig::Neo4j(config) => Reader::Neo4j(
                Neo4jReader::connect(config, &self.schema)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?,
            ),
        };

        let producer = match self.producer {
            #[cfg(feature = "kafka")]
            ProducerConfig::Kafka(config) => Producer::Kafka(
                KafkaProducer::connect(config)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?,
            ),
        };

        let checkpoint = Checkpoint::new(build_context.checkpoint_path, self.name.clone());
        let sink = RuntimeSink::new(channel, reader, self.serializer, producer, checkpoint)
            .map_err(|_| EngineError::ConnectionError("Error building runtime sink".to_string()))?;

        let sink = (self.name, sink.to_runnable());
        Ok(vec![sink])
    }
}
