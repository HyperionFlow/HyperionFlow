use hyperion_core::{
    components::log::checkpoint::Checkpoint,
    message::{
        control_message::ControlMessage,
        event::{EventMessage, RecordEventMessage},
        process::ProcessMessage,
    },
    schema::Schema,
    validatable::{Validatable, ValidationError},
};
use hyperion_lang::scan_mode::ScanMode;
use serde::Deserialize;

use crate::runtime::processor::RuntimeProcessor;
use crate::{
    config::{
        comm::DuplexSyncChannel,
        processor::{Processor, ProcessorConfig, ProcessorConfigType},
        trigger::TriggerType,
    },
    runtime::{
        engine::{BuildContext, EngineError},
        runnable::{Runnable, ToRunnable},
        task::RuntimeTask,
    },
};
use hyperion_sql::compiler::SystemFieldResolver;

#[cfg(feature = "cypher")]
use hyperion_cypher::processor::Neo4jProcessor;
#[cfg(feature = "mql")]
use hyperion_mql::processor::MongoDBProcessor;
#[cfg(feature = "sql")]
use hyperion_sql::stores::postgres::processor::PostgreSQLProcessor;

#[derive(Debug, Deserialize)]
pub struct TaskConfig {
    pub name: String,
    pub schema: Schema,
    pub processor: ProcessorConfig,
}

impl Validatable for TaskConfig {
    fn validate(&self) -> Result<(), ValidationError> {
        Self::field_string_empty("name", &self.name)?;
        self.processor.validate()?;
        Ok(())
    }
}

impl TaskConfig {
    pub fn build_processor(
        build_context: &BuildContext<'_>,
        schema: &Schema,
        channel: DuplexSyncChannel<ControlMessage, ProcessMessage>,
        config: ProcessorConfig,
        scan_mode: ScanMode,
    ) -> Result<Processor, EngineError> {
        match config.config_type {
            #[cfg(feature = "sql")]
            ProcessorConfigType::Postgres(config) => {
                let processor = PostgreSQLProcessor::connect(
                    config,
                    build_context.logical_plan,
                    schema,
                    SystemFieldResolver::new(
                        "_key".to_string(),
                        "_ingestion_time".to_string(),
                        "_processing_time".to_string(),
                    ),
                    scan_mode,
                )
                .map_err(|e| EngineError::ConnectionError(e.to_string()))?;
                Ok(Processor::Postgres(RuntimeProcessor::new(
                    processor, channel,
                )))
            }
            #[cfg(feature = "mql")]
            ProcessorConfigType::Mongodb(config) => {
                let processor =
                    MongoDBProcessor::connect(config, build_context.logical_plan, schema)
                        .map_err(|e| EngineError::ConnectionError(e.to_string()))?;
                Ok(Processor::Mongodb(RuntimeProcessor::new(
                    processor, channel,
                )))
            }
            #[cfg(feature = "cypher")]
            ProcessorConfigType::Neo4j(config) => {
                let processor = Neo4jProcessor::connect(config, build_context.logical_plan, schema)
                    .map_err(|e| EngineError::ConnectionError(e.to_string()))?;
                Ok(Processor::Neo4j(RuntimeProcessor::new(processor, channel)))
            }
        }
    }

    pub fn build(
        self,
        build_context: &BuildContext<'_>,
        source_channel: DuplexSyncChannel<ControlMessage, Vec<EventMessage>>,
        target_channel: DuplexSyncChannel<Vec<RecordEventMessage>, ControlMessage>,
        task_processor_channel: DuplexSyncChannel<ProcessMessage, ControlMessage>,
        processor_task_channel: DuplexSyncChannel<ControlMessage, ProcessMessage>,
        trigger: TriggerType,
        scan_mode: ScanMode,
    ) -> Result<Vec<(String, Box<dyn Runnable<Output = Result<(), EngineError>>>)>, EngineError>
    {
        let processor = Self::build_processor(
            build_context,
            &self.schema,
            processor_task_channel,
            self.processor,
            scan_mode,
        )?
        .to_runnable();

        let checkpoint = Checkpoint::new(build_context.checkpoint_path, self.name.clone());
        let task = RuntimeTask::new(
            target_channel,
            source_channel,
            task_processor_channel,
            trigger,
            checkpoint,
        )
        .map_err(|_| EngineError::ConnectionError("Error building runtime task".to_string()))?;

        let processor = (format!("{}_PROCESSOR", self.name), processor);
        let task = (self.name, task.to_runnable());
        Ok(vec![task, processor])
    }
}
