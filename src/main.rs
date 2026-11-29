mod check;
mod config;
mod docs;
mod init;

use clap::{Parser, Subcommand};
use config::CONFIG_FILE_NAME;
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
    Init {
        #[arg(
            long,
            default_value = "docs",
            help = "Directory containing documentation"
        )]
        docs_dir: String,
    },
    #[command(about = "Check documentation files against their schemas")]
    Check,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { docs_dir } => match init::run(&docs_dir) {
            Ok(()) => {
                println!("Created {CONFIG_FILE_NAME}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        Commands::Check => match check::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
    }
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

        match cli.command {
            Commands::Init { docs_dir } => assert_eq!(docs_dir, "docs"),
            Commands::Check => unreachable!(),
        }
    }

    #[test]
    fn parses_custom_docs_dir() {
        let cli = Cli::try_parse_from(["documu", "init", "--docs-dir", "documentation"]).unwrap();

        match cli.command {
            Commands::Init { docs_dir } => assert_eq!(docs_dir, "documentation"),
            Commands::Check => unreachable!(),
        }
    }
}
