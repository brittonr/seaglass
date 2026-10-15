mod commands;
mod execution;

const STANZA_RESULT_LIMIT: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub passed: bool,
    pub stanzas: Vec<StanzaResult>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StanzaResult {
    pub start_line: usize,
    pub outcome: StanzaOutcome,
    pub events: Vec<Event>,
    pub hidden_success_events: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StanzaOutcome {
    Success,
    ExpectedFailure,
    AcknowledgedBug,
    Failure,
    UnexpectedSuccess,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub line: usize,
    pub command: String,
    pub kind: EventKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Output,
    Assertion,
    Error,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error(transparent)]
    Grammar(#[from] crate::transcript::grammar::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn run_fixture(markdown: &str) -> Result<Run> {
    let stanzas = crate::transcript::grammar::parse(markdown)?;
    Ok(run_stanzas(&stanzas))
}

pub fn run_stanzas(stanzas: &[crate::transcript::grammar::Stanza]) -> Run {
    debug_assert!(stanzas.len() <= STANZA_RESULT_LIMIT);
    debug_assert!(STANZA_RESULT_LIMIT > 0);

    let mut workspace = commands::Workspace::default();
    let mut stanza_results = Vec::with_capacity(stanzas.len());
    for stanza in stanzas {
        stanza_results.push(execution::run_stanza(stanza, &mut workspace));
    }
    let is_passed = stanza_results.iter().all(|result| {
        matches!(
            result.outcome,
            StanzaOutcome::Success | StanzaOutcome::ExpectedFailure
        )
    });

    Run {
        passed: is_passed,
        stanzas: stanza_results,
    }
}

#[cfg(test)]
mod tests;
