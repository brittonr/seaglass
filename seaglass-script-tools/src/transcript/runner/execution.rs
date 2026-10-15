const HIDDEN_EVENT_INCREMENT: usize = 1;
const UNEXPECTED_SUCCESS_EVENT_CAPACITY: usize = 1;

struct StanzaFlags {
    is_error_expected: bool,
    is_bug_acknowledged: bool,
    is_success_hidden: bool,
}

struct StanzaState {
    events: Vec<super::Event>,
    hidden_success_events: usize,
    captured_error: Option<super::commands::FixtureError>,
    has_assertion_error: bool,
}

struct OutcomeFacts {
    is_error_expected: bool,
    is_bug_acknowledged: bool,
    has_error: bool,
    has_assertion_error: bool,
}

pub(super) fn run_stanza(
    stanza: &crate::transcript::grammar::Stanza,
    workspace: &mut super::commands::Workspace,
) -> super::StanzaResult {
    debug_assert!(!stanza.commands.is_empty());
    debug_assert!(stanza.start_line > 0);

    let flags = stanza_flags(stanza);
    let mut state = StanzaState {
        events: Vec::with_capacity(
            stanza
                .commands
                .len()
                .saturating_add(UNEXPECTED_SUCCESS_EVENT_CAPACITY),
        ),
        hidden_success_events: 0,
        captured_error: None,
        has_assertion_error: false,
    };

    for command in &stanza.commands {
        if should_skip_after_error(command.kind, &state) {
            continue;
        }
        run_command(command, workspace, flags.is_success_hidden, &mut state);
    }

    let outcome = stanza_outcome(OutcomeFacts {
        is_error_expected: flags.is_error_expected,
        is_bug_acknowledged: flags.is_bug_acknowledged,
        has_error: state.captured_error.is_some(),
        has_assertion_error: state.has_assertion_error,
    });
    if let Some(event) = unexpected_success_event(stanza.start_line, outcome) {
        state.events.push(event);
    }

    super::StanzaResult {
        start_line: stanza.start_line,
        outcome,
        events: state.events,
        hidden_success_events: state.hidden_success_events,
    }
}

fn stanza_flags(stanza: &crate::transcript::grammar::Stanza) -> StanzaFlags {
    StanzaFlags {
        is_error_expected: stanza
            .modifiers
            .contains(&crate::transcript::grammar::Modifier::Error),
        is_bug_acknowledged: stanza
            .modifiers
            .contains(&crate::transcript::grammar::Modifier::Bug),
        is_success_hidden: stanza
            .modifiers
            .contains(&crate::transcript::grammar::Modifier::Hide),
    }
}

fn should_skip_after_error(
    command_kind: crate::transcript::grammar::CommandKind,
    state: &StanzaState,
) -> bool {
    state.captured_error.is_some() && !can_assert_captured_error(command_kind)
}

fn run_command(
    command: &crate::transcript::grammar::Command,
    workspace: &mut super::commands::Workspace,
    is_success_hidden: bool,
    state: &mut StanzaState,
) {
    match super::commands::execute_command(command, workspace, state.captured_error.as_ref()) {
        Ok(message) => handle_success(command, message, is_success_hidden, state),
        Err(error) => handle_error(command, error, state),
    }
}

fn handle_success(
    command: &crate::transcript::grammar::Command,
    message: String,
    is_success_hidden: bool,
    state: &mut StanzaState,
) {
    if is_success_hidden {
        state.hidden_success_events = state
            .hidden_success_events
            .saturating_add(HIDDEN_EVENT_INCREMENT);
        return;
    }
    state.events.push(super::Event {
        line: command.line,
        command: command.source.clone(),
        kind: event_kind_for(command.kind),
        message,
    });
}

fn handle_error(
    command: &crate::transcript::grammar::Command,
    error: super::commands::FixtureError,
    state: &mut StanzaState,
) {
    state.events.push(super::Event {
        line: command.line,
        command: command.source.clone(),
        kind: super::EventKind::Error,
        message: error.message.clone(),
    });
    if is_assertion_command(command.kind) {
        state.has_assertion_error = true;
    } else {
        state.captured_error = Some(error);
    }
}

fn unexpected_success_event(
    start_line: usize,
    outcome: super::StanzaOutcome,
) -> Option<super::Event> {
    if outcome != super::StanzaOutcome::UnexpectedSuccess {
        return None;
    }
    Some(super::Event {
        line: start_line,
        command: "stanza".to_string(),
        kind: super::EventKind::Error,
        message: "expected structured failure but stanza succeeded".to_string(),
    })
}

fn can_assert_captured_error(command_kind: crate::transcript::grammar::CommandKind) -> bool {
    matches!(
        command_kind,
        crate::transcript::grammar::CommandKind::AssertError
            | crate::transcript::grammar::CommandKind::AssertContains
    )
}

fn is_assertion_command(command_kind: crate::transcript::grammar::CommandKind) -> bool {
    matches!(
        command_kind,
        crate::transcript::grammar::CommandKind::AssertOutputSchema
            | crate::transcript::grammar::CommandKind::AssertRows
            | crate::transcript::grammar::CommandKind::AssertContains
            | crate::transcript::grammar::CommandKind::AssertProvenance
            | crate::transcript::grammar::CommandKind::AssertError
    )
}

fn stanza_outcome(facts: OutcomeFacts) -> super::StanzaOutcome {
    match (
        facts.is_error_expected,
        facts.is_bug_acknowledged,
        facts.has_error,
        facts.has_assertion_error,
    ) {
        (true, _, _, true) => super::StanzaOutcome::Failure,
        (false, true, _, true) => super::StanzaOutcome::AcknowledgedBug,
        (false, false, _, true) => super::StanzaOutcome::Failure,
        (true, _, true, false) => super::StanzaOutcome::ExpectedFailure,
        (true, _, false, false) => super::StanzaOutcome::UnexpectedSuccess,
        (false, true, true, false) => super::StanzaOutcome::AcknowledgedBug,
        (false, _, true, false) => super::StanzaOutcome::Failure,
        (false, _, false, false) => super::StanzaOutcome::Success,
    }
}

fn event_kind_for(command_kind: crate::transcript::grammar::CommandKind) -> super::EventKind {
    match command_kind {
        crate::transcript::grammar::CommandKind::AssertOutputSchema
        | crate::transcript::grammar::CommandKind::AssertRows
        | crate::transcript::grammar::CommandKind::AssertContains
        | crate::transcript::grammar::CommandKind::AssertProvenance
        | crate::transcript::grammar::CommandKind::AssertError => super::EventKind::Assertion,
        crate::transcript::grammar::CommandKind::PipelineNew
        | crate::transcript::grammar::CommandKind::InputCsv
        | crate::transcript::grammar::CommandKind::TransformAdd
        | crate::transcript::grammar::CommandKind::ValidationAdd
        | crate::transcript::grammar::CommandKind::Run => super::EventKind::Output,
    }
}
