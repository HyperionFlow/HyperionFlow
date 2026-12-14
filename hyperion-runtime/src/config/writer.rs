use hyperion_core::validatable::{Validatable, ValidationError};

use serde::Deserialize;

#[cfg(feature = "cypher")]
use hyperion_cypher::writer::{Neo4jWriter, Neo4jWriterConfiguration};
#[cfg(feature = "mql")]
use hyperion_mql::writer::{MongoDBWriter, MongoDBWriterConfiguration};
#[cfg(feature = "sql")]
use hyperion_sql::stores::postgres::writer::{PostgreSQLWriter, PostgreSQLWriterConfiguration};

use crate::runtime::{
    engine::EngineError,
    runnable::{Runnable, ToRunnable},
    writer::RuntimeWriter,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "config")]
#[serde(deny_unknown_fields)]
pub enum WriterConfig {
    #[cfg(feature = "sql")]
    Postgres(PostgreSQLWriterConfiguration),
    #[cfg(feature = "mql")]
    Mongodb(MongoDBWriterConfiguration),
    #[cfg(feature = "cypher")]
    Neo4j(Neo4jWriterConfiguration),
}

impl Validatable for WriterConfig {
    fn validate(&self) -> Result<(), ValidationError> {
        match self {
            #[cfg(feature = "sql")]
            WriterConfig::Postgres(postgres) => postgres.validate(),
            #[cfg(feature = "mql")]
            WriterConfig::Mongodb(mongodb) => mongodb.validate(),
            #[cfg(feature = "cypher")]
            WriterConfig::Neo4j(neo4j) => neo4j.validate(),
        }
    }
}

pub enum Writer {
    #[cfg(feature = "sql")]
    Postgres(RuntimeWriter<PostgreSQLWriter>),
    #[cfg(feature = "mql")]
    Mongodb(RuntimeWriter<MongoDBWriter>),
    #[cfg(feature = "cypher")]
    Neo4j(RuntimeWriter<Neo4jWriter>),
}

impl Writer {
    pub fn to_runnable(self) -> Box<dyn Runnable<Output = Result<(), EngineError>>> {
        match self {
            #[cfg(feature = "sql")]
            Writer::Postgres(writer_component) => writer_component.to_runnable(),
            #[cfg(feature = "mql")]
            Writer::Mongodb(writer_component) => writer_component.to_runnable(),
            #[cfg(feature = "cypher")]
            Writer::Neo4j(writer_component) => writer_component.to_runnable(),
        }
    }
}
