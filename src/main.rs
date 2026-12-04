mod check;
mod config;
mod diagnostic;
mod docs;
mod error;
mod init;
mod names;
mod outline;
mod schema;
mod skills;

use clap::{Parser, Subcommand};
use outline::{ColorMode, OutlineScope};
use schema::SchemaType;
use std::path::PathBuf;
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
    #[command(about = "Print a document schema")]
    Schema {
        #[command(subcommand)]
        schema_type: SchemaType,
    },
    #[command(about = "Manage the bundled agent skills")]
    Skills {
        #[command(subcommand)]
        action: SkillsCommand,
    },
    #[command(about = "Print the qualified names of code items")]
    Names {
        #[arg(help = "Files or directories to read (defaults to current directory)")]
        paths: Vec<PathBuf>,
        #[arg(long, help = "Include private items")]
        all: bool,
    },
    #[command(about = "Print the code outline (types and signatures)")]
    Outline {
        #[arg(help = "Files or directories to outline (defaults to current directory)")]
        paths: Vec<PathBuf>,
        #[arg(long, help = "Include private declarations")]
        all: bool,
        #[arg(
            long,
            value_enum,
            default_value_t = ColorMode::Auto,
            help = "When to colorize output"
        )]
        color: ColorMode,
    },
}

#[derive(Subcommand)]
enum SkillsCommand {
    #[command(about = "Write the bundled agent skills into .agents/skills")]
    Install,
    #[command(about = "Overwrite .agents/skills with the bundled agent skills")]
    Update,
}

impl Commands {
    fn run(self) -> error::Result<ExitCode> {
        match self {
            Commands::Init { docs_dir } => {
                init::run(std::path::Path::new(&docs_dir))?;
                Ok(ExitCode::SUCCESS)
            }
            Commands::Check => {
                let clean = check::run()?;
                Ok(if clean {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                })
            }
            Commands::Schema { schema_type } => {
                schema::run(schema_type)?;
                Ok(ExitCode::SUCCESS)
            }
            Commands::Skills { action } => {
                match action {
                    SkillsCommand::Install => skills::run_install(),
                    SkillsCommand::Update => skills::run_update(),
                }?;
                Ok(ExitCode::SUCCESS)
            }
            Commands::Names { paths, all } => {
                let scope = if all {
                    OutlineScope::All
                } else {
                    OutlineScope::Public
                };
                names::run(&paths, scope)?;
                Ok(ExitCode::SUCCESS)
            }
            Commands::Outline { paths, all, color } => {
                let scope = if all {
                    OutlineScope::All
                } else {
                    OutlineScope::Public
                };
                outline::run(&paths, scope, color)?;
                Ok(ExitCode::SUCCESS)
            }
        }
    }
}

fn main() -> ExitCode {
    match Cli::parse().command.run() {
        Ok(exit_code) => exit_code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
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
            _ => unreachable!(),
        }
    }

    #[test]
    fn parses_custom_docs_dir() {
        let cli = Cli::try_parse_from(["documu", "init", "--docs-dir", "documentation"]).unwrap();

        match cli.command {
            Commands::Init { docs_dir } => assert_eq!(docs_dir, "documentation"),
            _ => unreachable!(),
        }
    }

    #[test]
    fn parses_schema_command() {
        for (argument, expected) in [
            ("purpose", SchemaType::Purpose),
            ("glossary", SchemaType::Glossary),
            ("adr", SchemaType::Adr),
        ] {
            let cli = Cli::try_parse_from(["documu", "schema", argument]).unwrap();

            match cli.command {
                Commands::Schema { schema_type } => assert_eq!(schema_type, expected),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn parses_skills_install_command() {
        let cli = Cli::try_parse_from(["documu", "skills", "install"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Skills {
                action: SkillsCommand::Install
            }
        ));
    }

    #[test]
    fn parses_skills_update_command() {
        let cli = Cli::try_parse_from(["documu", "skills", "update"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Skills {
                action: SkillsCommand::Update
            }
        ));
    }

    #[test]
    fn parses_outline_command() {
        let cli = Cli::try_parse_from(["documu", "outline", "--all", "--color", "always", "src"])
            .unwrap();

        match cli.command {
            Commands::Outline { paths, all, color } => {
                assert!(all);
                assert_eq!(color, ColorMode::Always);
                assert_eq!(paths, vec![PathBuf::from("src")]);
            }
            _ => unreachable!(),
        }
    }
}
