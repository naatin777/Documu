use clap::{Parser, Subcommand};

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

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init => println!("init is not implemented yet"),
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

        assert!(matches!(cli.command, Commands::Init));
    }
}
