//! A091: `seaglass-config-nickel` mirrors the execution receipt schema version it derives the
//! receipt contract from; the mirror must equal the executor's constant.

pub(super) const OWNER_PATH: &str = "seaglass-pipeline/src/executor/audit_receipt.rs";
pub(super) const MIRROR_PATH: &str = "seaglass-config-nickel/src/derivation/first.rs";
const CONSTANT_DECLARATION: &str = "const EXECUTION_RECEIPT_SCHEMA_VERSION: u32 =";

struct Declared {
    line: usize,
    value: String,
}

pub(super) fn findings(files: &[super::SourceFile]) -> Vec<super::Finding> {
    let owner = declared(files, OWNER_PATH);
    let mirror = declared(files, MIRROR_PATH);
    match (owner, mirror) {
        (Some(owner), Some(mirror)) if owner.value == mirror.value => Vec::new(),
        (Some(owner), Some(mirror)) => vec![super::finding(
            super::Rule::ReceiptSchemaVersionMirror,
            MIRROR_PATH,
            Some(mirror.line),
            format!(
                "EXECUTION_RECEIPT_SCHEMA_VERSION is {} here but {} in {OWNER_PATH}:{}; bump both and regenerate src/contracts/generated/receipt.ncl",
                mirror.value, owner.value, owner.line
            ),
        )],
        (owner, mirror) => {
            let missing = if owner.is_none() { OWNER_PATH } else { MIRROR_PATH };
            debug_assert!(owner.is_none() || mirror.is_none());
            vec![super::finding(
                super::Rule::ReceiptSchemaVersionMirror,
                missing,
                None,
                format!("`{CONSTANT_DECLARATION} N;` not found; update the mirror check if it moved"),
            )]
        }
    }
}

fn declared(files: &[super::SourceFile], path: &str) -> Option<Declared> {
    let file = files.iter().find(|file| file.path == path)?;
    file.text.lines().enumerate().find_map(|(index, line)| {
        let (_, value) = line.split_once(CONSTANT_DECLARATION)?;
        Some(Declared {
            line: super::line_number(index),
            value: value.trim().trim_end_matches(';').trim().to_string(),
        })
    })
}
