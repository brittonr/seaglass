const CASE_COUNT_FIELD: &str = "case_count";
const CI_PROPERTY_IGNORE_REASON: &str = "reserved for opt-in CI property coverage";
const COMMAND_FIELD: &str = "command";
const COVERAGE_GUIDE_PATH: &str = "docs/stress-property-coverage-rail.md";
const DEFAULT_FILTER_KEY: &str = "default-filter";
const EVIDENCE_DIR_ENV: &str = "SEAGLASS_PROPERTY_FAILURE_EVIDENCE_DIR=";
const FAILURE_OUTPUT_KEY: &str = "failure-output = \"immediate-final\"";
const MINIMIZED_INPUT_FIELD: &str = "minimized_failing_input";
const MUTATION_RUNNER_COMMAND: &str = "scripts/run-mutation-oracle-rail.sh";
const MUTATION_RECEIPT_PATH: &str = "target/mutation-oracle/receipt.json";
const NEXTEST_CONFIG_PATH: &str = ".config/nextest.toml";
const PROPERTY_CASES_ENV: &str = "PROPTEST_CASES=";
const PROPERTY_IGNORE_REASON: &str = "reserved for opt-in property and stress coverage";
const PROPERTY_SEED_ENV: &str = "PROPTEST_RNG_SEED=";
const PROPERTY_STRESS_PROFILE: &str = "[profile.property-stress]";
const RETRIES_ZERO_KEY: &str = "retries = 0";
const REVISION_FIELD: &str = "revision";
const RUN_IGNORED_ONLY_FLAG: &str = "--run-ignored only";
const SEED_FIELD: &str = "seed";
const SLOW_TIMEOUT_KEY: &str = "slow-timeout";

const REQUIRED_PROFILE_BINARIES: &[&str] = &[
    "binary(prop_cache_invariants)",
    "binary(prop_memory_budget)",
    "binary(stress_executor)",
    "binary(stress_native_cache)",
    "binary(prop_conditional_split)",
    "binary(prop_metamorphic)",
    "binary(prop_sql_self_oracle)",
];

const REQUIRED_POLICY_TOKENS: &[&str] = &[
    RUN_IGNORED_ONLY_FLAG,
    PROPERTY_CASES_ENV,
    PROPERTY_SEED_ENV,
    EVIDENCE_DIR_ENV,
    REVISION_FIELD,
    COMMAND_FIELD,
    SEED_FIELD,
    CASE_COUNT_FIELD,
    MINIMIZED_INPUT_FIELD,
    MUTATION_RUNNER_COMMAND,
    MUTATION_RECEIPT_PATH,
];

const REQUIRED_PROFILE_TOKENS: &[&str] = &[
    PROPERTY_STRESS_PROFILE,
    DEFAULT_FILTER_KEY,
    SLOW_TIMEOUT_KEY,
    RETRIES_ZERO_KEY,
    FAILURE_OUTPUT_KEY,
];

const TEST_FILES: &[IgnoredFile] = &[
    IgnoredFile {
        path: "seaglass-pipeline/tests/prop_cache_invariants.rs",
        reason: PROPERTY_IGNORE_REASON,
    },
    IgnoredFile {
        path: "seaglass-pipeline/tests/prop_memory_budget.rs",
        reason: PROPERTY_IGNORE_REASON,
    },
    IgnoredFile {
        path: "seaglass-pipeline/tests/stress_executor.rs",
        reason: PROPERTY_IGNORE_REASON,
    },
    IgnoredFile {
        path: "seaglass-pipeline/tests/stress_native_cache.rs",
        reason: PROPERTY_IGNORE_REASON,
    },
    IgnoredFile {
        path: "seaglass-transformations/tests/prop_conditional_split.rs",
        reason: CI_PROPERTY_IGNORE_REASON,
    },
    IgnoredFile {
        path: "seaglass-sql/tests/prop_metamorphic.rs",
        reason: PROPERTY_IGNORE_REASON,
    },
    IgnoredFile {
        path: "seaglass-sql/tests/prop_sql_self_oracle.rs",
        reason: PROPERTY_IGNORE_REASON,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Valid,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("stress/property coverage rail missing token in {artifact}: {token}")]
    MissingToken {
        artifact: &'static str,
        token: &'static str,
    },
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy)]
struct IgnoredFile {
    path: &'static str,
    reason: &'static str,
}

#[derive(Clone, Copy)]
struct TextArtifact<'a> {
    name: &'static str,
    text: &'a str,
}

struct PolicyTexts<'a> {
    nextest_config: &'a str,
    coverage_guide: &'a str,
}

struct IgnoredArtifact {
    file: IgnoredFile,
    contents: String,
}

pub fn run_check(repo_root: &std::path::Path) -> Result<Outcome> {
    let nextest_config = read_required_file(repo_root, NEXTEST_CONFIG_PATH)?;
    let coverage_guide = read_required_file(repo_root, COVERAGE_GUIDE_PATH)?;
    let ignored_tests = read_ignored_tests(repo_root)?;

    validate_policy_texts(
        PolicyTexts {
            nextest_config: &nextest_config,
            coverage_guide: &coverage_guide,
        },
        &ignored_tests,
    )?;
    println!("stress/property coverage rail valid: profile=property-stress");
    Ok(Outcome::Valid)
}

fn read_required_file(repo_root: &std::path::Path, path: &'static str) -> Result<String> {
    std::fs::read_to_string(repo_root.join(path)).map_err(|source| Error::ReadFile { path, source })
}

fn read_ignored_tests(repo_root: &std::path::Path) -> Result<Vec<IgnoredArtifact>> {
    let mut artifacts = Vec::with_capacity(TEST_FILES.len());
    for file in TEST_FILES {
        let contents = read_required_file(repo_root, file.path)?;
        artifacts.push(IgnoredArtifact {
            file: *file,
            contents,
        });
    }
    Ok(artifacts)
}

fn validate_policy_texts(texts: PolicyTexts<'_>, ignored_tests: &[IgnoredArtifact]) -> Result<()> {
    debug_assert!(!texts.nextest_config.is_empty());
    debug_assert!(!texts.coverage_guide.is_empty());

    require_all_tokens(
        TextArtifact {
            name: NEXTEST_CONFIG_PATH,
            text: texts.nextest_config,
        },
        REQUIRED_PROFILE_TOKENS,
    )?;
    require_all_tokens(
        TextArtifact {
            name: NEXTEST_CONFIG_PATH,
            text: texts.nextest_config,
        },
        REQUIRED_PROFILE_BINARIES,
    )?;
    require_all_tokens(
        TextArtifact {
            name: COVERAGE_GUIDE_PATH,
            text: texts.coverage_guide,
        },
        REQUIRED_POLICY_TOKENS,
    )?;
    validate_ignored_markers(ignored_tests)
}

fn require_all_tokens(artifact: TextArtifact<'_>, tokens: &[&'static str]) -> Result<()> {
    for token in tokens {
        require_token(artifact, token)?;
    }
    Ok(())
}

fn require_token(artifact: TextArtifact<'_>, token: &'static str) -> Result<()> {
    if artifact.text.contains(token) {
        Ok(())
    } else {
        Err(Error::MissingToken {
            artifact: artifact.name,
            token,
        })
    }
}

fn validate_ignored_markers(ignored_tests: &[IgnoredArtifact]) -> Result<()> {
    for artifact in ignored_tests {
        require_token(
            TextArtifact {
                name: artifact.file.path,
                text: &artifact.contents,
            },
            artifact.file.reason,
        )?;
    }
    Ok(())
}
