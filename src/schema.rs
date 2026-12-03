use crate::docs::{
    ADR_SCHEMA_YAML, GLOSSARY_SCHEMA_YAML, GOALS_SCHEMA_YAML, PURPOSE_SCHEMA_YAML,
    REQUIREMENTS_SCHEMA_YAML,
};
use crate::error::Result;
use clap::Subcommand;
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Subcommand)]
pub enum SchemaType {
    #[command(about = "Print the purpose.yml schema")]
    Purpose,
    #[command(about = "Print the glossary.yml schema")]
    Glossary,
    #[command(about = "Print the ADR schema")]
    Adr,
    #[command(about = "Print the goal file schema")]
    Goals,
    #[command(about = "Print the requirement file schema")]
    Requirements,
}

impl SchemaType {
    fn yaml(self) -> &'static str {
        match self {
            Self::Purpose => PURPOSE_SCHEMA_YAML,
            Self::Glossary => GLOSSARY_SCHEMA_YAML,
            Self::Adr => ADR_SCHEMA_YAML,
            Self::Goals => GOALS_SCHEMA_YAML,
            Self::Requirements => REQUIREMENTS_SCHEMA_YAML,
        }
    }
}

pub fn write(schema_type: SchemaType, writer: &mut impl Write) -> Result<()> {
    writer.write_all(schema_type.yaml().as_bytes())?;
    Ok(())
}

pub fn run(schema_type: SchemaType) -> Result<()> {
    write(schema_type, &mut io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_schema_for_each_type() {
        assert_eq!(SchemaType::Purpose.yaml(), PURPOSE_SCHEMA_YAML);
        assert_eq!(SchemaType::Glossary.yaml(), GLOSSARY_SCHEMA_YAML);
        assert_eq!(SchemaType::Adr.yaml(), ADR_SCHEMA_YAML);
        assert_eq!(SchemaType::Goals.yaml(), GOALS_SCHEMA_YAML);
        assert_eq!(SchemaType::Requirements.yaml(), REQUIREMENTS_SCHEMA_YAML);
    }

    #[test]
    fn writes_schema_verbatim() {
        let mut output = Vec::new();

        write(SchemaType::Purpose, &mut output).unwrap();

        assert_eq!(output, PURPOSE_SCHEMA_YAML.as_bytes());
    }
}
