//! Explicit Polars collection policy and adapter.
//!
//! Pure policy classifies caller-supplied override facts. The imperative adapter
//! reads the two Polars engine variables immediately before collection, rejects
//! active overrides, and requests the in-memory engine explicitly.
//!
//! Process environment must remain immutable during a collection. Rust process
//! environment is global, so a host that mutates it concurrently is unsupported.

use polars::prelude::{DataFrame, Engine, LazyFrame, PolarsError, PolarsResult};
use polars_core::query_result::QueryResult;

// r[impl polars-compat.engine-policy]
// r[impl polars-compat.engine-policy.affinity]
// r[impl polars-compat.engine-policy.env-bounds]
// r[impl polars-compat.engine-policy.closeout]

/// Polars variable that forces its streaming engine when set to `1`.
pub const POLARS_FORCE_STREAMING_ENV: &str = "POLARS_FORCE_STREAMING";
/// Polars variable that opportunistically selects streaming when set to `1`.
pub const POLARS_AUTO_STREAMING_ENV: &str = "POLARS_AUTO_STREAMING";
/// Exact value that activates either Polars streaming override.
pub const POLARS_STREAMING_OVERRIDE_ENABLED_VALUE: &str = "1";
/// Stable, redaction-safe context stored in Seaglass audit receipts.
pub const IN_MEMORY_ENGINE_POLICY_CONTEXT: &str =
    "polars_engine_policy=in_memory;polars_streaming_overrides=reject_enabled";

const FORCE_STREAMING_ERROR: &str =
    "Seaglass in-memory engine policy rejects POLARS_FORCE_STREAMING=1";
const AUTO_STREAMING_ERROR: &str =
    "Seaglass in-memory engine policy rejects POLARS_AUTO_STREAMING=1";
const BOTH_STREAMING_ERROR: &str =
    "Seaglass in-memory engine policy rejects POLARS_FORCE_STREAMING=1 and POLARS_AUTO_STREAMING=1";
const MULTIPLE_RESULTS_ERROR: &str =
    "Seaglass in-memory collection received multiple query results";

/// Boolean facts that mirror the two Polars `0.55.2` override checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamingOverrideFacts {
    /// `POLARS_FORCE_STREAMING=1` was observed.
    pub force_streaming_enabled: bool,
    /// `POLARS_AUTO_STREAMING=1` was observed.
    pub auto_streaming_enabled: bool,
}

/// Pure decision for the fixed Seaglass in-memory policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InMemoryEngineDecision {
    /// No active override can change the requested engine.
    UseInMemory,
    /// At least one unsupported override is active.
    RejectOverrides {
        force_streaming_enabled: bool,
        auto_streaming_enabled: bool,
    },
}

impl InMemoryEngineDecision {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every closed engine-policy decision needs an explicit stable diagnostic"
        )
    )]
    const fn rejection_diagnostic(self) -> Option<&'static str> {
        match self {
            Self::UseInMemory => None,
            Self::RejectOverrides {
                force_streaming_enabled: true,
                auto_streaming_enabled: true,
            } => Some(BOTH_STREAMING_ERROR),
            Self::RejectOverrides {
                force_streaming_enabled: true,
                auto_streaming_enabled: false,
            } => Some(FORCE_STREAMING_ERROR),
            Self::RejectOverrides {
                force_streaming_enabled: false,
                auto_streaming_enabled: true,
            } => Some(AUTO_STREAMING_ERROR),
            Self::RejectOverrides {
                force_streaming_enabled: false,
                auto_streaming_enabled: false,
            } => None,
        }
    }
}

/// Classify explicit override facts without I/O or process-state access.
pub const fn decide_in_memory_engine(facts: StreamingOverrideFacts) -> InMemoryEngineDecision {
    if facts.force_streaming_enabled || facts.auto_streaming_enabled {
        return InMemoryEngineDecision::RejectOverrides {
            force_streaming_enabled: facts.force_streaming_enabled,
            auto_streaming_enabled: facts.auto_streaming_enabled,
        };
    }
    InMemoryEngineDecision::UseInMemory
}

/// Capture only enabled/disabled state. Raw environment values do not escape.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the Polars collection adapter is the imperative shell that captures vendor engine override facts"
    )
)]
pub fn capture_streaming_override_facts() -> StreamingOverrideFacts {
    StreamingOverrideFacts {
        force_streaming_enabled: override_is_enabled(POLARS_FORCE_STREAMING_ENV),
        auto_streaming_enabled: override_is_enabled(POLARS_AUTO_STREAMING_ENV),
    }
}

/// Reject an unsupported process engine context before execution starts.
pub fn ensure_supported_process_engine() -> PolarsResult<StreamingOverrideFacts> {
    let facts = capture_streaming_override_facts();
    validate_override_facts(facts)?;
    Ok(facts)
}

/// Every production `LazyFrame` collection; Seaglass chunking is not Polars streaming, keep it off.
pub trait InMemoryCollect {
    /// Collect with explicit `Engine::InMemory` after the override preflight.
    fn collect_in_memory(self) -> PolarsResult<DataFrame>;
}

impl InMemoryCollect for LazyFrame {
    fn collect_in_memory(self) -> PolarsResult<DataFrame> {
        collect_in_memory_with_facts(self, capture_streaming_override_facts())
    }
}

fn collect_in_memory_with_facts(
    lazy_frame: LazyFrame,
    facts: StreamingOverrideFacts,
) -> PolarsResult<DataFrame> {
    validate_override_facts(facts)?;
    let result = lazy_frame.collect_with_engine(Engine::InMemory)?;
    single_dataframe(result)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime Polars error construction is not part of the const policy interface"
    )
)]
fn validate_override_facts(facts: StreamingOverrideFacts) -> PolarsResult<()> {
    let decision = decide_in_memory_engine(facts);
    match decision.rejection_diagnostic() {
        Some(diagnostic) => Err(PolarsError::ComputeError(diagnostic.into())),
        None => Ok(()),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "this leaf is the imperative Polars environment adapter"
    )
)]
fn override_is_enabled(name: &str) -> bool {
    std::env::var(name).as_deref() == Ok(POLARS_STREAMING_OVERRIDE_ENABLED_VALUE)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime Polars result extraction owns DataFrame and error values"
    )
)]
fn single_dataframe(result: QueryResult) -> PolarsResult<DataFrame> {
    match result {
        QueryResult::Single(dataframe) => Ok(dataframe),
        QueryResult::Multiple(_) => Err(PolarsError::ComputeError(MULTIPLE_RESULTS_ERROR.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::df;
    use polars::prelude::IntoLazy;

    const EXPECTED_ROWS: usize = 2;

    // r[verify polars-compat.engine-policy.affinity]
    #[test]
    fn explicit_in_memory_collection_preserves_rows() -> PolarsResult<()> {
        let input = df!("value" => ["first", "second"])?;
        let output =
            collect_in_memory_with_facts(input.clone().lazy(), StreamingOverrideFacts::default())?;

        assert_eq!(output, input);
        assert_eq!(output.height(), EXPECTED_ROWS);
        Ok(())
    }

    // r[verify polars-compat.engine-policy.env-bounds]
    #[test]
    fn pure_policy_accepts_only_inactive_overrides() {
        let accepted = decide_in_memory_engine(StreamingOverrideFacts::default());
        let rejected = [
            StreamingOverrideFacts {
                force_streaming_enabled: true,
                auto_streaming_enabled: false,
            },
            StreamingOverrideFacts {
                force_streaming_enabled: false,
                auto_streaming_enabled: true,
            },
            StreamingOverrideFacts {
                force_streaming_enabled: true,
                auto_streaming_enabled: true,
            },
        ];

        assert_eq!(accepted, InMemoryEngineDecision::UseInMemory);
        for facts in rejected {
            assert!(matches!(
                decide_in_memory_engine(facts),
                InMemoryEngineDecision::RejectOverrides { .. }
            ));
        }
    }

    // r[verify polars-compat.engine-policy.env-bounds]
    #[test]
    fn collection_rejects_each_active_override_before_polars() -> PolarsResult<()> {
        let cases = [
            (
                StreamingOverrideFacts {
                    force_streaming_enabled: true,
                    auto_streaming_enabled: false,
                },
                POLARS_FORCE_STREAMING_ENV,
            ),
            (
                StreamingOverrideFacts {
                    force_streaming_enabled: false,
                    auto_streaming_enabled: true,
                },
                POLARS_AUTO_STREAMING_ENV,
            ),
            (
                StreamingOverrideFacts {
                    force_streaming_enabled: true,
                    auto_streaming_enabled: true,
                },
                POLARS_FORCE_STREAMING_ENV,
            ),
        ];

        for (facts, expected_name) in cases {
            let lazy_frame = df!("value" => ["unchanged"])?.lazy();
            let error = collect_in_memory_with_facts(lazy_frame, facts)
                .expect_err("an active Polars streaming override must fail closed");
            assert!(error.to_string().contains(expected_name));
            assert!(!error.to_string().contains("unchanged"));
        }
        Ok(())
    }

    #[test]
    fn process_adapter_matches_the_captured_override_decision() -> PolarsResult<()> {
        let facts = capture_streaming_override_facts();
        let result = df!("value" => ["observed"])?.lazy().collect_in_memory();

        if facts.force_streaming_enabled || facts.auto_streaming_enabled {
            let error = result.expect_err("active process overrides must fail closed");
            let diagnostic = error.to_string();
            if facts.force_streaming_enabled {
                assert!(diagnostic.contains(POLARS_FORCE_STREAMING_ENV));
            }
            if facts.auto_streaming_enabled {
                assert!(diagnostic.contains(POLARS_AUTO_STREAMING_ENV));
            }
            return Ok(());
        }

        let output = result?;
        assert_eq!(output.height(), 1);
        assert_eq!(output.column("value")?.str()?.get(0), Some("observed"));
        Ok(())
    }

    #[test]
    fn multiple_query_results_fail_closed_without_silent_empty_output() {
        let result = QueryResult::Multiple(vec![DataFrame::empty(), DataFrame::empty()]);
        let error = single_dataframe(result)
            .expect_err("multiple query results must not become an empty DataFrame");

        assert!(error.to_string().contains(MULTIPLE_RESULTS_ERROR));
    }
}
