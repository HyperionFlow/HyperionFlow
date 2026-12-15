use std::fmt::Display;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemField {
    Window,
    Key,
    ProcessingTime,
    IngestionTime,
}

impl Display for SystemField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            SystemField::Window => "__WINDOW__",
            SystemField::Key => "__KEY__",
            SystemField::ProcessingTime => "__PROCESSING_TIME__",
            SystemField::IngestionTime => "__INGESTION_TIME__",
        };

        write!(f, "{s}")
    }
}
