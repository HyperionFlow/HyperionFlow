use hyperion_core::{
    components::store::{error::StoreError, processor::StoreProcessor},
    message::process::{Operation, ProcessMessage, TimeRange},
    schema::Schema,
    validatable::Validatable,
};
use hyperion_lang::{algebra_ast::LogicalPlan, scan_mode::ScanMode};
use postgres::Statement;
use serde::Deserialize;
use tracing::{debug, trace};

use crate::{
    compiler::{SQLQueryCompiler, SystemFieldResolver},
    query::QueryBuilder,
    stores::postgres::{
        client::PostgreSQLClient, config::PostgreSQLConfiguration, database::PostgreSQL,
        error::PostgreSQLError,
    },
    table::{Column, Table},
};

#[derive(Debug, Deserialize)]
pub struct PostgreSQLProcessorConfiguration {
    #[serde(flatten)]
    client_config: PostgreSQLConfiguration,
    #[serde(default)]
    _output_name: String,
}

impl Validatable for PostgreSQLProcessorConfiguration {
    fn validate(&self) -> Result<(), hyperion_core::validatable::ValidationError> {
        self.client_config.validate()?;
        Ok(())
    }
}

#[allow(dead_code)]
pub struct PostgreSQLProcessor {
    client: PostgreSQLClient,
    table: Table,
    query: String,
    statement: Statement,
}

impl PostgreSQLProcessor {
    pub fn connect(
        config: PostgreSQLProcessorConfiguration,
        plan: &LogicalPlan,
        schema: &Schema,
        resolver: SystemFieldResolver,
        scan_mode: ScanMode,
    ) -> Result<Self, PostgreSQLError> {
        let PostgreSQLProcessorConfiguration {
            client_config,
            _output_name: _,
        } = config;

        let mut client = PostgreSQLClient::connect(client_config)?;

        debug!("Compiling SQL query");
        let mut compiler = SQLQueryCompiler::new(resolver, scan_mode);
        let query = plan.fold(&mut compiler)?.build(&PostgreSQL)?;

        let mut table = Table::derive_from_schema(schema);
        //Self::extend_table(&mut table)?;
        Self::create_table(&mut client, &table)?;

        debug!("Preparing SQL statement for query {query}");
        let statement = client.prepare_statement(&query)?;

        Ok(PostgreSQLProcessor {
            client,
            table,
            query,
            statement,
        })
    }

    fn extend_table(table: &mut Table) -> Result<(), PostgreSQLError> {
        let processing_time_column = Column::new(
            "_processing_time",
            crate::value_types::SQLValueType::Timestamp,
            false,
            Some(String::from("extract(epoch from now())")),
        )?;
        table.add_column(processing_time_column)?;

        Ok(())
    }

    fn create_table(client: &mut PostgreSQLClient, table: &Table) -> Result<(), PostgreSQLError> {
        let table_query = QueryBuilder::create_table(table.name.clone(), &table.columns, true)?;
        client.execute_ddl(&table_query)?;

        Ok(())
    }
}

impl PostgreSQLProcessor {
    pub fn process_range_query(&mut self, data: TimeRange) -> Result<(), StoreError> {
        let res = self.client.pgclient.execute(
            &self.statement,
            &[data.lower().as_i64_ref(), data.upper().as_i64_ref()],
        );

        if let Err(e) = res {
            if let Some(e) = e.as_db_error() {
                return Err(PostgreSQLError::from(e).into());
            }

            return Err(PostgreSQLError::ExecuteError(e.to_string()).into());
        } else if let Ok(n) = res {
            trace!("Altered {n} rows")
        }

        Ok(())
    }

    pub fn process_window_query(&mut self, data: TimeRange) -> Result<(), StoreError> {
        let res = self.client.pgclient.execute(
            &self.statement,
            &[data.lower().as_i64_ref(), data.upper().as_i64_ref()],
        );

        if let Err(e) = res {
            if let Some(e) = e.as_db_error() {
                return Err(PostgreSQLError::from(e).into());
            }

            return Err(PostgreSQLError::ExecuteError(e.to_string()).into());
        } else if let Ok(n) = res {
            trace!("Altered {n} rows")
        }

        Ok(())
    }
}

impl StoreProcessor for PostgreSQLProcessor {
    fn process(&mut self, m: ProcessMessage) -> Result<(), StoreError> {
        trace!("Executing query {:?}", self.statement);
        match m.operation {
            Operation::Range => self.process_range_query(m.data),
            Operation::Window => self.process_window_query(m.data),
        }
    }
}
