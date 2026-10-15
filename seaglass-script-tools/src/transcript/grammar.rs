mod parsing;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Error,
    Bug,
    Hide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stanza {
    pub start_line: usize,
    pub modifiers: Vec<Modifier>,
    pub commands: Vec<Command>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub line: usize,
    pub kind: CommandKind,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    PipelineNew,
    InputCsv,
    TransformAdd,
    ValidationAdd,
    Run,
    AssertOutputSchema,
    AssertRows,
    AssertContains,
    AssertProvenance,
    AssertError,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("empty transcript modifier at line {line}")]
    EmptyModifier { line: usize },
    #[error("duplicate transcript modifier `{modifier}` at line {line}")]
    DuplicateModifier { line: usize, modifier: String },
    #[error("unsupported transcript modifier `{modifier}` at line {line}")]
    UnsupportedModifier { line: usize, modifier: String },
    #[error("unsupported transcript command `{command}` at line {line}")]
    UnsupportedCommand { line: usize, command: String },
    #[error("empty transcript stanza starting at line {line}")]
    EmptyStanza { line: usize },
    #[error("unterminated transcript stanza starting at line {line}")]
    UnterminatedStanza { line: usize },
}

pub type Result<T> = std::result::Result<T, Error>;

pub const SUPPORTED_COMMANDS: &[&str] = &[
    "pipeline.new",
    "input.csv",
    "transform.add",
    "validation.add",
    "run",
    "assert.output-schema",
    "assert.rows",
    "assert.contains",
    "assert.provenance",
    "assert.error",
];

pub fn parse(markdown: &str) -> Result<Vec<Stanza>> {
    parsing::parse(markdown)
}
