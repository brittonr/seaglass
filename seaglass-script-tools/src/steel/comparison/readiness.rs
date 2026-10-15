#[path = "readiness/builder.rs"]
mod builder;
#[path = "readiness/validate.rs"]
mod validate;

const PROFILE_FIELD: &str = "profile";
const COMMAND_FIELD: &str = "command";
const REVISION_FIELD: &str = "revision";
const EXIT_STATUS_FIELD: &str = "exit_status";
const CHECKER_FIELD: &str = "checker";
const SOURCE_ARTIFACTS_FIELD: &str = "source_artifacts";
const NON_PROMOTING_FIELD: &str = "non_promoting";
const STATUS_FIELD: &str = "status";
const PUBLIC_PRODUCTION_CLAIM_FIELD: &str = "public_production_claim";

const PROFILE_PREFIX: &str = "profile:";
const COMMAND_PREFIX: &str = "command:";
const REVISION_PREFIX: &str = "revision:";
const EXIT_STATUS_PREFIX: &str = "exit_status:";
const CHECKER_PREFIX: &str = "checker:";
const SOURCE_ARTIFACTS_PREFIX: &str = "source_artifacts:";
const NON_PROMOTING_PREFIX: &str = "non_promoting:";
const STATUS_PREFIX: &str = "status:";
const PUBLIC_PRODUCTION_CLAIM_PREFIX: &str = "public_production_claim:";

const PUBLIC_PRODUCTION_PROFILE: &str = "public-production";
const STEEL_COMPARISON_CHECKER: &str = "steel-comparison";
const ADVISORY_PASS_STATUS: &str = "advisory-pass";
const ADVISORY_FAIL_STATUS: &str = "advisory-fail";
const BLOCKED_STATUS: &str = "blocked";
const TRUE_VALUE: &str = "true";
const FALSE_VALUE: &str = "false";
const STALE_ARTIFACT_PREFIX: &str = "stale:";
const MISSING_ARTIFACT_PREFIX: &str = "missing:";
const LIST_SEPARATOR: char = '|';
const COMMAND_SUCCESS_EXIT_STATUS: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub profile: String,
    pub command: String,
    pub revision: String,
    pub exit_status: i32,
    pub checker: String,
    pub source_artifacts: Vec<String>,
    pub non_promoting: bool,
    pub status: String,
    pub public_production_claim: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("missing receipt field: {field}")]
    MissingField { field: &'static str },
    #[error("invalid receipt field {field}: {message}")]
    InvalidField {
        field: &'static str,
        message: String,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn parse_and_validate_receipt(receipt: &str) -> Result<Receipt> {
    let parsed = parse_receipt(receipt)?;
    validate::receipt(&parsed)?;
    Ok(parsed)
}

fn parse_receipt(receipt: &str) -> Result<Receipt> {
    debug_assert!(receipt.is_char_boundary(receipt.len()));
    debug_assert!(!PROFILE_FIELD.is_empty());

    let mut draft = builder::Draft::default();
    for line in receipt.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((field, value)) = field_value(trimmed) else {
            continue;
        };
        apply_field(FieldInput {
            draft: &mut draft,
            field,
            value,
        })?;
    }
    draft.build()
}

fn field_value(line: &str) -> Option<(&str, &str)> {
    let (field, value) = line.split_once(':')?;
    Some((field, value.trim()))
}

struct FieldInput<'a, 'b> {
    draft: &'a mut builder::Draft,
    field: &'b str,
    value: &'b str,
}

fn apply_field(input: FieldInput<'_, '_>) -> Result<()> {
    debug_assert!(input.field.is_char_boundary(input.field.len()));
    debug_assert!(input.value.is_char_boundary(input.value.len()));

    match input.field {
        PROFILE_FIELD => input.draft.profile = Some(input.value.to_string()),
        COMMAND_FIELD => input.draft.command = Some(input.value.to_string()),
        REVISION_FIELD => input.draft.revision = Some(input.value.to_string()),
        EXIT_STATUS_FIELD => input.draft.exit_status = Some(parse_exit_status(input.value)?),
        CHECKER_FIELD => input.draft.checker = Some(input.value.to_string()),
        SOURCE_ARTIFACTS_FIELD => input.draft.source_artifacts = Some(parse_list(input.value)),
        NON_PROMOTING_FIELD => {
            input.draft.non_promoting = Some(parse_bool(BoolField {
                field: NON_PROMOTING_PREFIX,
                value: input.value,
            })?);
        }
        STATUS_FIELD => input.draft.status = Some(input.value.to_string()),
        PUBLIC_PRODUCTION_CLAIM_FIELD => {
            input.draft.public_production_claim = Some(parse_bool(BoolField {
                field: PUBLIC_PRODUCTION_CLAIM_PREFIX,
                value: input.value,
            })?);
        }
        _ => {}
    }
    Ok(())
}

fn parse_exit_status(value: &str) -> Result<i32> {
    value.parse::<i32>().map_err(|source| Error::InvalidField {
        field: EXIT_STATUS_PREFIX,
        message: format!("exit status must be an integer: {source}"),
    })
}

struct BoolField<'a> {
    field: &'static str,
    value: &'a str,
}

fn parse_bool(input: BoolField<'_>) -> Result<bool> {
    match input.value {
        TRUE_VALUE => Ok(true),
        FALSE_VALUE => Ok(false),
        other => Err(Error::InvalidField {
            field: input.field,
            message: format!("expected true or false, got {other}"),
        }),
    }
}

fn parse_list(value: &str) -> Vec<String> {
    value
        .split(LIST_SEPARATOR)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

#[cfg(test)]
#[path = "readiness/tests.rs"]
mod tests;
