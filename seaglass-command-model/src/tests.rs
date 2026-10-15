use super::*;
use chrono::TimeZone;

const FIXED_TEST_YEAR: i32 = 2026;
const FIXED_TEST_MONTH: u32 = 1;
const FIXED_TEST_DAY: u32 = 1;
const FIXED_TEST_HOUR: u32 = 0;
const FIXED_TEST_MINUTE: u32 = 0;
const SUCCESS_COMMAND_SECOND: u32 = 0;
const FAILING_COMMAND_SECOND: u32 = 1;

fn fixed_test_timestamp(second: u32) -> chrono::DateTime<chrono::Utc> {
    chrono::Utc
        .with_ymd_and_hms(
            FIXED_TEST_YEAR,
            FIXED_TEST_MONTH,
            FIXED_TEST_DAY,
            FIXED_TEST_HOUR,
            FIXED_TEST_MINUTE,
            second,
        )
        .single()
        .expect("fixed test timestamp is valid")
}

#[derive(Debug)]
struct RenameCommand {
    name: String,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl RenameCommand {
    fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            created_at: fixed_test_timestamp(SUCCESS_COMMAND_SECOND),
        }
    }
}

impl Command for RenameCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        state.write().metadata.description = self.name.clone();
        Ok(())
    }

    fn description(&self) -> String {
        format!("rename to {}", self.name)
    }

    fn timestamp(&self) -> chrono::DateTime<chrono::Utc> {
        self.created_at
    }
}

#[derive(Debug)]
struct FailingCommand {
    attempted_name: String,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl FailingCommand {
    fn new(attempted_name: impl Into<String>) -> Self {
        Self {
            attempted_name: attempted_name.into(),
            created_at: fixed_test_timestamp(FAILING_COMMAND_SECOND),
        }
    }
}

impl Command for FailingCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        state.write().metadata.description = self.attempted_name.clone();
        Err(CommandError::ExecutionFailed(
            "intentional failure".to_string(),
        ))
    }

    fn description(&self) -> String {
        "failing rename".to_string()
    }

    fn timestamp(&self) -> chrono::DateTime<chrono::Utc> {
        self.created_at
    }
}

#[derive(Debug)]
struct ActionCommand {
    name: String,
    action_type: seaglass_ui_model::history::HistoryActionType,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl ActionCommand {
    fn new(
        name: impl Into<String>,
        action_type: seaglass_ui_model::history::HistoryActionType,
    ) -> Self {
        Self {
            name: name.into(),
            action_type,
            created_at: fixed_test_timestamp(SUCCESS_COMMAND_SECOND),
        }
    }
}

impl Command for ActionCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        state.write().metadata.description = self.name.clone();
        Ok(())
    }

    fn description(&self) -> String {
        format!("action {}", self.name)
    }

    fn timestamp(&self) -> chrono::DateTime<chrono::Utc> {
        self.created_at
    }

    fn action_type(&self) -> seaglass_ui_model::history::HistoryActionType {
        self.action_type.clone()
    }
}

include!("tests/first.rs");
include!("tests/second.rs");
