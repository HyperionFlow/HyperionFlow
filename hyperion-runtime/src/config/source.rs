use hyperion_core::{
    batch::Batch,
    components::log::checkpoint::Checkpoint,
    message::{control_message::ControlMessage, event::RecordEventMessage},
    schema::Schema,
    validatable::Validatable,
};
use serde::Deserialize;

#[cfg(feature = "sql")]
use crate::runtime::writer::RuntimeWriter;
use crate::{
    config::{
        comm::DuplexSyncChannel,
        consumer::{Consumer, ConsumerConfig},
        deserializer::DeserializerType,
        writer::{Writer, WriterConfig},
    },
    runtime::{
        engine::{BuildContext, EngineError},
        runnable::{Runnable, ToRunnable},
        source::RuntimeSource,
    },
};

#[cfg(feature = "cypher")]
use hyperion_cypher::writer::Neo4jWriter;
#[cfg(feature = "kafka")]
use hyperion_kafka::consumer::KafkaConsumer;
#[cfg(feature = "mql")]
use hyperion_mql::writer::MongoDBWriter;
#[cfg(feature = "sql")]
use hyperion_sql::stores::postgres::writer::PostgreSQLWriter;

#[derive(Debug, Deserialize)]
pub struct SourceConfig {
    pub name: String,
    pub schema: Schema,
    pub consumer: ConsumerConfig,
    pub writer: WriterConfig,
    pub deserializer: DeserializerType,
}

impl Validatable for SourceConfig {
    fn validate(&self) -> Result<(), hyperion_core::validatable::ValidationError> {
        self.consumer.validate()?;
        self.writer.validate()?;
        Ok(())
    }
}

impl SourceConfig {
    fn build_external(config: ConsumerConfig) -> Result<Consumer, EngineError> {
        let external: Consumer = match config {
            #[cfg(feature = "kafka")]
            ConsumerConfig::Kafka(kafka) => Consumer::Kafka(
                KafkaConsumer::connect(kafka)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?,
            ),
        };

        Ok(external)
    }

    fn build_writer(
        config: WriterConfig,
        channel: DuplexSyncChannel<ControlMessage, Batch>,
        build_context: &BuildContext<'_>,
        schema: &Schema,
    ) -> Result<Writer, EngineError> {
        let writer = match config {
            #[cfg(feature = "sql")]
            WriterConfig::Postgres(config) => {
                let writer = PostgreSQLWriter::connect(config, schema)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?;
                Writer::Postgres(RuntimeWriter::new(writer, channel))
            }
            #[cfg(feature = "mql")]
            WriterConfig::Mongodb(config) => {
                let writer = MongoDBWriter::connect(config, schema)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?;
                Writer::Mongodb(RuntimeWriter::new(writer, channel))
            }
            #[cfg(feature = "cypher")]
            WriterConfig::Neo4j(config) => {
                let writer = Neo4jWriter::connect(config, schema)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?;
                Writer::Neo4j(RuntimeWriter::new(writer, channel))
            }
        };

        Ok(writer)
    }

    pub fn build(
        self,
        build_context: &BuildContext<'_>,
        writer_source_channel: DuplexSyncChannel<ControlMessage, Batch>,
        source_writer_channel: DuplexSyncChannel<Batch, ControlMessage>,
        source_target_channel: DuplexSyncChannel<Vec<RecordEventMessage>, ControlMessage>,
    ) -> Result<Vec<(String, Box<dyn Runnable<Output = Result<(), EngineError>>>)>, EngineError>
    {
        let external = Self::build_external(self.consumer)?;
        let writer = Self::build_writer(
            self.writer,
            writer_source_channel,
            build_context,
            &self.schema,
        )?
        .to_runnable();

        let checkpoint = Checkpoint::new(build_context.checkpoint_path, self.name.clone());
        let source = RuntimeSource::new(
            external,
            self.deserializer,
            source_writer_channel,
            source_target_channel,
            checkpoint,
        )
        .map_err(|_| EngineError::ConnectionError("Error building runtime source".to_string()))?;

        let writer = (format!("{}_WRITER", self.name), writer);
        let source = (self.name, source.to_runnable());
        Ok(vec![source, writer])
    }
}
