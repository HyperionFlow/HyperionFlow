use hyperion_core::{
    components::store::processor::StoreProcessor,
    validatable::{Validatable, ValidationError},
};

use serde::Deserialize;

#[cfg(feature = "cypher")]
use hyperion_cypher::processor::{Neo4jProcessor, Neo4jProcessorConfiguration};
#[cfg(feature = "mql")]
use hyperion_mql::processor::{MongoDBProcessor, MongoDBProcessorConfiguration};
#[cfg(feature = "sql")]
use hyperion_sql::stores::postgres::processor::{
    PostgreSQLProcessor, PostgreSQLProcessorConfiguration,
};

#[cfg(feature = "sql")]
use crate::runtime::processor::RuntimeProcessor;
use crate::runtime::{
    engine::EngineError,
    runnable::{Runnable, ToRunnable},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessorConfig {
    pub query: String,
    #[serde(rename = "config")]
    pub config_type: ProcessorConfigType,
}

impl Validatable for ProcessorConfig {
    fn validate(&self) -> Result<(), ValidationError> {
        Self::field_string_empty("query", &self.query)?;
        self.config_type.validate()?;
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
#[serde(deny_unknown_fields)]
pub enum ProcessorConfigType {
    #[cfg(feature = "sql")]
    Postgres(PostgreSQLProcessorConfiguration),
    #[cfg(feature = "mql")]
    Mongodb(MongoDBProcessorConfiguration),
    #[cfg(feature = "cypher")]
    Neo4j(Neo4jProcessorConfiguration),
}

impl Validatable for ProcessorConfigType {
    fn validate(&self) -> Result<(), ValidationError> {
        match self {
            #[cfg(feature = "sql")]
            ProcessorConfigType::Postgres(postgres) => postgres.validate(),
            #[cfg(feature = "mql")]
            ProcessorConfigType::Mongodb(mongodb) => mongodb.validate(),
            #[cfg(feature = "cypher")]
            ProcessorConfigType::Neo4j(neo4j) => neo4j.validate(),
        }
    }
}

pub enum Processor {
    #[cfg(feature = "sql")]
    Postgres(RuntimeProcessor<PostgreSQLProcessor>),
    #[cfg(feature = "mql")]
    Mongodb(RuntimeProcessor<MongoDBProcessor>),
    #[cfg(feature = "cypher")]
    Neo4j(RuntimeProcessor<Neo4jProcessor>),
}
pub fn test(config: ProcessorConfigType) -> RuntimeProcessor<Box<dyn StoreProcessor>> {
    match config {
        ProcessorConfigType::Postgres(postgre_sqlprocessor_configuration) => RuntimeProcessor::n,
        ProcessorConfigType::Mongodb(mongo_dbprocessor_configuration) => todo!(),
        ProcessorConfigType::Neo4j(neo4j_processor_configuration) => todo!(),
    }
}

impl Processor {
    pub fn to_runnable(self) -> Box<dyn Runnable<Output = Result<(), EngineError>>> {
        match self {
            #[cfg(feature = "sql")]
            Processor::Postgres(processor_component) => processor_component.to_runnable(),
            #[cfg(feature = "mql")]
            Processor::Mongodb(processor_component) => processor_component.to_runnable(),
            #[cfg(feature = "cypher")]
            Processor::Neo4j(processor_component) => processor_component.to_runnable(),
        }
    }
}
