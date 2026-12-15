use std::collections::HashSet;

use hyperion_core::schema::Schema;
use serde::Deserialize;
use serde::Serialize;

use crate::error::SQLError;
use crate::value_types::SQLValueType;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Column {
    pub name: String,
    pub data_type: SQLValueType,
    pub nullable: bool,
    #[serde(default)]
    pub default: Option<String>,
}

impl Column {
    const RESERVERD_NAMES: &[&str] = &["_ingestion_time", "_key", "_begin_window", ""];

    pub fn new(
        name: impl Into<String>,
        data_type: SQLValueType,
        nullable: bool,
        default: Option<String>,
    ) -> Result<Self, SQLError> {
        let name = name.into();

        let column = Column {
            name,
            data_type,
            nullable,
            default,
        };

        column.check()?;

        Ok(column)
    }

    pub fn check(&self) -> Result<(), SQLError> {
        if self.name.is_empty() {
            return Err(SQLError::InvalidColumn(String::from("Empty column name")));
        }

        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
}

impl Table {
    pub fn new(name: impl Into<String>, columns: Vec<Column>) -> Result<Self, SQLError> {
        let table = Table {
            name: name.into(),
            columns,
        };

        table.check()?;

        Ok(table)
    }

    /// Derive SQL table from [`Schema`]
    pub fn derive_from_schema(schema: &Schema) -> Table {
        let name = schema.name.clone();
        let columns: Vec<Column> = schema
            .fields
            .iter()
            .map(|f| {
                let v = SQLValueType::try_from(f.data_type.clone()).unwrap();
                Column::new(
                    f.name.clone(),
                    v,
                    f.nullable,
                    f.default_value.clone().map(|x| x.to_string().unwrap()),
                )
                .unwrap()
            })
            .collect();

        Self { name, columns }
    }

    pub fn check(&self) -> Result<(), SQLError> {
        let set: HashSet<&String> = self.columns.iter().map(|c| &c.name).collect();

        if set.len() != self.columns.len() {
            return Err(SQLError::InvalidTable(String::from(
                "Duplicate column names",
            )));
        }

        for c in self.columns.iter() {
            c.check()?;
        }

        Ok(())
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_column_names(&self) -> Vec<&String> {
        self.columns.iter().map(|c| &c.name).collect()
    }

    pub fn add_column(&mut self, column: Column) -> Result<(), SQLError> {
        for c in self.columns.iter() {
            if c.name == column.name {
                return Err(SQLError::InvalidColumn(format!(
                    "Column {} already exists in table {}",
                    column.name, self.name,
                )));
            }
        }

        self.columns.push(column);

        Ok(())
    }
}
