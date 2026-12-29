use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "dsot",
    version,
    about = "DSOT — local-first, peer-to-peer music library manager"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print DSOT CLI and core runtime information.
    Info,
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    match cli.command {
        Command::Info => {
            println!("dsot-cli v{}", env!("CARGO_PKG_VERSION"));
            println!("dsot-core v{}", dsot_core::CORE_VERSION);
        }
    }

    Ok(())
}
