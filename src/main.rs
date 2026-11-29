mod config;

use clap::{Parser, Subcommand};
use config::{CONFIG_FILE_NAME, create_config_file};
use std::process::ExitCode;

#[derive(Parser)]
#[command(version, about = "Documu CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    #[command(about = "Initialize a Documu project")]
    Init,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init => match run_init() {
            Ok(()) => {
                println!("Created {CONFIG_FILE_NAME}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
    }
}

fn run_init() -> std::io::Result<()> {
    let dir = std::env::current_dir()?;
    create_config_file(&dir).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn command_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_init_command() {
        let cli = Cli::try_parse_from(["documu", "init"]).unwrap();

        assert!(matches!(cli.command, Commands::Init));
    }
}
