use clap::Parser;
use tracing::Level;

#[derive(Debug, Parser)]
pub struct Args {
    #[arg(short, long)]
    pub config_file: String,

    #[arg(short, long)]
    pub log_level: Level,
}
