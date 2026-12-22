pub enum ScanMode {
    Incremental { cursor_field: String },
    Windowed,
}
