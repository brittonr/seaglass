/// Current version for Steel script fingerprint canonicalization.
pub const STEEL_SCRIPT_FINGERPRINT_VERSION: &str = "seaglass-steel-script-v1";
/// Current evaluator identity for Steel runtime provenance/cache keys.
pub const STEEL_EVALUATOR_VERSION: &str = "seaglass-steel-evaluator-v1";

/// Maximum script bytes accepted by the initial boundary.
pub const DEFAULT_MAX_SCRIPT_BYTES: u32 = 64 * 1024;

/// Maximum input rows accepted by the initial boundary.
pub const DEFAULT_MAX_INPUT_ROWS: u32 = 65_536;

/// Maximum output rows accepted by the initial boundary.
pub const DEFAULT_MAX_OUTPUT_ROWS: u32 = 65_536;

/// Maximum nested value depth accepted by the initial boundary.
pub const DEFAULT_MAX_VALUE_DEPTH: u16 = 64;

/// Supported allowlisted prelude version for the initial boundary.
pub const DEFAULT_PRELUDE_VERSION: &str = "seaglass-steel-prelude-v1";

const FORBIDDEN_SCRIPT_TOKENS: &[&str] = &[
    "create-directory!",
    "delete-file!",
    "open-input-file",
    "open-output-file",
    "call-with-input-file",
    "call-with-output-file",
    "system",
    "spawn-process",
    "wait->stdout",
    "which",
    "git-clone",
    "git-pull",
    "http-get",
    "ureq",
    "instant/now",
    "rng->gen-usize",
    "rng->gen-range",
    "load-dylib",
    "require-builtin",
];
