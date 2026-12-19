//! Deterministic parallel multi-source fan-out for independent `io.source_endpoints`.

type EndpointSpec = seaglass_kernel::pipeline::config::ProviderEndpointSpec;
type EndpointCapability = seaglass_registry_model::ProviderHostCapability;
type ProviderReceipt = seaglass_registry_model::ExecutionReceipt;
type SourceReadOutcome =
    Result<(polars::prelude::DataFrame, ProviderReceipt), super::first::ProviderSourceError>;

#[cfg(not(target_arch = "wasm32"))]
const MAX_PARALLEL_SOURCE_FANOUT: usize = 8;

/// Failure returned when one or more named source endpoints fail during fan-out.
///
/// Preserves deterministic `BTreeMap` key-order semantics: `prior_receipts` contains all
/// succeeded sources ordered before the first failing alias, plus `failing_receipt` if present.
#[derive(Debug)]
pub(crate) struct ParallelSourceFailure {
    pub(crate) prior_receipts: Vec<ProviderReceipt>,
    pub(crate) error: crate::executor::ExecutorError,
    pub(crate) failing_receipt: Option<Box<ProviderReceipt>>,
}

/// Read all configured named `source_endpoints` concurrently (on native targets when >= 2)
/// while returning results or errors in exact deterministic `BTreeMap` key order.
pub(crate) fn read_source_endpoints_parallel(
    endpoints: &std::collections::BTreeMap<String, EndpointSpec>,
    host: &EndpointCapability,
) -> Result<Vec<(String, polars::prelude::DataFrame, ProviderReceipt)>, Box<ParallelSourceFailure>>
{
    debug_assert!(!endpoints.is_empty());
    let ordered: Vec<(&String, &EndpointSpec)> = endpoints.iter().collect();
    debug_assert_eq!(ordered.len(), endpoints.len());

    let outcomes = dispatch_source_wave(&ordered, host);
    merge_ordered_outcomes(&ordered, outcomes)
}

#[cfg(not(target_arch = "wasm32"))]
fn dispatch_source_wave(
    ordered: &[(&String, &EndpointSpec)],
    host: &EndpointCapability,
) -> Vec<SourceReadOutcome> {
    debug_assert!(MAX_PARALLEL_SOURCE_FANOUT > 0);
    if ordered.len() <= 1 {
        return ordered
            .iter()
            .map(|(_, endpoint)| super::fourth::read_source_detailed(endpoint, host))
            .collect();
    }
    let mut outcomes = Vec::with_capacity(ordered.len());
    for wave in ordered.chunks(MAX_PARALLEL_SOURCE_FANOUT) {
        let wave_results = std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(wave.len());
            for (_, endpoint) in wave {
                let spec = *endpoint;
                handles.push(scope.spawn(move || super::fourth::read_source_detailed(spec, host)));
            }
            let mut joined = Vec::with_capacity(handles.len());
            for handle in handles {
                let item = match handle.join() {
                    Ok(outcome) => outcome,
                    Err(_) => Err(super::first::ProviderSourceError {
                        error: crate::executor::ExecutorError::BoundaryViolation(
                            "parallel provider source worker panicked".into(),
                        ),
                        receipt: None,
                    }),
                };
                joined.push(item);
            }
            joined
        });
        outcomes.extend(wave_results);
    }
    debug_assert_eq!(outcomes.len(), ordered.len());
    outcomes
}

#[cfg(target_arch = "wasm32")]
fn dispatch_source_wave(
    ordered: &[(&String, &EndpointSpec)],
    host: &EndpointCapability,
) -> Vec<SourceReadOutcome> {
    ordered
        .iter()
        .map(|(_, endpoint)| super::fourth::read_source_detailed(endpoint, host))
        .collect()
}

fn merge_ordered_outcomes(
    ordered: &[(&String, &EndpointSpec)],
    outcomes: Vec<SourceReadOutcome>,
) -> Result<Vec<(String, polars::prelude::DataFrame, ProviderReceipt)>, Box<ParallelSourceFailure>>
{
    debug_assert_eq!(ordered.len(), outcomes.len());
    let mut resolved = Vec::with_capacity(ordered.len());
    for ((alias, _), outcome) in ordered.iter().zip(outcomes) {
        match outcome {
            Ok((frame, receipt)) => resolved.push(((*alias).clone(), frame, receipt)),
            Err(failure) => {
                let prior_receipts = resolved
                    .into_iter()
                    .map(|(_, _, receipt)| receipt)
                    .collect();
                return Err(Box::new(ParallelSourceFailure {
                    prior_receipts,
                    error: failure.error,
                    failing_receipt: failure.receipt,
                }));
            }
        }
    }
    debug_assert_eq!(resolved.len(), ordered.len());
    Ok(resolved)
}
