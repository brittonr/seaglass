//! Conservative detection of node configuration that reads the run timestamp.
//!
//! The run timestamp reaches node data only through SQL clock functions:
//! `seaglass-sql` translates `NOW`, `CURRENT_TIMESTAMP`, and `CURRENT_DATE`
//! only when given an explicit timestamp, and it has no static detector.
//! Expression text is therefore scanned identifier by identifier. A false
//! positive (for example a column named `today`) only costs a re-execution.

use seaglass_types::pipeline::{Node, Transformation, Validation};

/// SQL identifiers whose value depends on the execution timestamp.
const CLOCK_IDENTIFIERS: [&str; 7] = [
    "NOW",
    "CURRENT_DATE",
    "CURRENT_TIME",
    "CURRENT_TIMESTAMP",
    "LOCALTIME",
    "LOCALTIMESTAMP",
    "TODAY",
];

/// Return true when executing `node` may read the run timestamp.
pub fn node_reads_clock(node: &Node) -> bool {
    debug_assert!(!node.id.is_empty());
    node.transformations.iter().any(transformation_reads_clock)
        || node.validations.iter().any(validation_reads_clock)
}

fn transformation_reads_clock(transformation: &Transformation) -> bool {
    if !transformation.enabled {
        return false;
    }
    let params = transformation
        .params
        .iter()
        .flat_map(|params| params.values());
    let custom = transformation
        .validate
        .as_ref()
        .and_then(|validate| validate.custom.as_ref());
    let where_clause = transformation.where_clause.as_ref();
    let mut texts = params.chain(where_clause).chain(custom);
    texts.any(|text| text_reads_clock(text))
}

fn validation_reads_clock(validation: &Validation) -> bool {
    if !validation.enabled {
        return false;
    }
    let where_clause = validation.where_clause.as_ref();
    let mut texts = validation.expression.iter().chain(where_clause);
    texts.any(|text| text_reads_clock(text))
}

fn text_reads_clock(text: &str) -> bool {
    text.split(|character: char| !is_identifier_char(character))
        .any(is_clock_identifier)
}

fn is_identifier_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn is_clock_identifier(identifier: &str) -> bool {
    CLOCK_IDENTIFIERS
        .iter()
        .any(|clock| identifier.eq_ignore_ascii_case(clock))
}
