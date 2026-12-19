//! Static true-E2E demo rows and story text.

pub(super) const TRUE_E2E_DEMO_CUSTOMER_IDS: [&str; super::TRUE_E2E_DEMO_ROW_COUNT] =
    ["1001", "1002", "1003"];
pub(super) const TRUE_E2E_DEMO_NAMES: [&str; super::TRUE_E2E_DEMO_ROW_COUNT] =
    [" Ada Lovelace ", " Grace Hopper ", " Katherine Johnson "];
pub(super) const TRUE_E2E_DEMO_EMAILS: [&str; super::TRUE_E2E_DEMO_ROW_COUNT] = [
    " ADA@Example.COM ",
    " GRACE@EXAMPLE.COM ",
    " Katherine@Example.COM ",
];
pub(super) const TRUE_E2E_DEMO_STATUSES: [&str; super::TRUE_E2E_DEMO_ROW_COUNT] =
    [" active ", " active ", " inactive "];
pub(super) const TRUE_E2E_DEMO_REGIONS: [&str; super::TRUE_E2E_DEMO_ROW_COUNT] =
    [" north ", " west ", " east "];
pub(super) const TRUE_E2E_DEMO_NOTES: [&str; super::TRUE_E2E_DEMO_ROW_COUNT] =
    [" prefers email ", " navy account ", " archive candidate "];
pub(super) const TRUE_E2E_DEMO_STORY_INPUT_LABEL: &str = "Dirty checked-in input";
pub(super) const TRUE_E2E_DEMO_STORY_OUTPUT_LABEL: &str = "Transformed local output";
pub(super) const TRUE_E2E_DEMO_STORY_NAME_BEFORE: &str = " Ada Lovelace ";
pub(super) const TRUE_E2E_DEMO_STORY_NAME_AFTER: &str = "ADA LOVELACE";
pub(super) const TRUE_E2E_DEMO_STORY_EMAIL_BEFORE: &str = " ADA@Example.COM ";
pub(super) const TRUE_E2E_DEMO_STORY_EMAIL_AFTER: &str = "ada@example.com";
pub(super) const TRUE_E2E_DEMO_STORY_STATUS_BEFORE: &str = " inactive ";
pub(super) const TRUE_E2E_DEMO_STORY_STATUS_AFTER: &str = "inactive";
pub(super) const TRUE_E2E_DEMO_STORY_NAME_EXPLANATION: &str =
    "Whitespace is removed and names become scan-friendly.";
pub(super) const TRUE_E2E_DEMO_STORY_EMAIL_EXPLANATION: &str =
    "Email addresses are trimmed and lowercased before export.";
pub(super) const TRUE_E2E_DEMO_STORY_STATUS_EXPLANATION: &str =
    "The inactive status remains visible for validation review.";
pub(super) const TRUE_E2E_DEMO_STORY_VALIDATION_TITLE: &str = "Intentional inactive-status handoff";
pub(super) const TRUE_E2E_DEMO_STORY_VALIDATION_MESSAGE: &str =
    "One inactive customer remains as the local validation moment.";
