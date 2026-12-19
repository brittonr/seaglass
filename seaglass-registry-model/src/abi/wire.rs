// DataPlanePayload, DataPlaneFormat, AbiLimits, AbiError, AbiErrorCode, AbiDiagnostic,
// DiagnosticSeverity, ExecutionReceipt, ExecutionMode, CacheDecision, ExecutionReceiptStatus,
// and CacheDenialReason are canonically defined in `seaglass-process-port-wire` and
// re-exported through `crate::abi`.

/// Pure cache-eligibility result used by host shells before cache lookup/write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CacheEligibility {
    pub decision: CacheDecision,
    pub denial_reason: Option<CacheDenialReason>,
}

impl CacheEligibility {
    pub const fn eligible_miss() -> Self {
        Self {
            decision: CacheDecision::Miss,
            denial_reason: None,
        }
    }

    pub const fn denied(reason: CacheDenialReason) -> Self {
        Self {
            decision: CacheDecision::NotEligible,
            denial_reason: Some(reason),
        }
    }
}

/// Fail-closed cache eligibility for provider capabilities.
pub fn evaluate_cache_eligibility(
    capabilities: &[ProviderCapability],
    explicitly_cache_safe: bool,
) -> CacheEligibility {
    if capabilities.is_empty() {
        return CacheEligibility::denied(CacheDenialReason::MissingCacheSafeCapability);
    }
    if capabilities
        .iter()
        .all(|capability| *capability == ProviderCapability::PureTransformPlan)
    {
        return CacheEligibility::eligible_miss();
    }
    if explicitly_cache_safe {
        return CacheEligibility::eligible_miss();
    }
    if capabilities.iter().any(is_cache_mutating_capability) {
        return CacheEligibility::denied(CacheDenialReason::CacheMutationRequiresExplicitPolicy);
    }
    CacheEligibility::denied(CacheDenialReason::AuthorityBearingCapabilityRequiresExplicitPolicy)
}

fn is_cache_mutating_capability(capability: &ProviderCapability) -> bool {
    matches!(capability, ProviderCapability::CacheWrite)
}
