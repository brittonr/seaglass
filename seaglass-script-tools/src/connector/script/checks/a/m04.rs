use super::*;

pub fn plan_s3_production_evidence_capture(
    explicit_opt_in: bool,
    policy: Option<&serde_json::Value>,
) -> Result<S3CapturePlan> {
    debug_assert!(!S3_CAPTURE_POLICY_SCHEMA.is_empty());
    debug_assert!(!S3_REQUIRED_ARTIFACT_FAMILIES.is_empty());

    let mut reasons = s3_initial_denial_reasons(explicit_opt_in);
    let Some(policy) = policy else {
        reasons.push("missing-host-policy");
        return Ok(S3CapturePlan::Denied {
            client_effects_allowed: false,
            reasons: reasons.into_sorted_vec(),
        });
    };

    push_s3_policy_identity_reasons(policy, &mut reasons)?;
    push_s3_policy_shape_reasons(policy, &mut reasons)?;
    push_s3_namespace_reasons(policy, &mut reasons)?;
    push_s3_adjacent_reasons(policy, &mut reasons);
    let bounds = s3_capture_bounds(policy, &mut reasons)?;
    Ok(s3_capture_plan_from_reasons(reasons, bounds))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3DenialReasons {
    items: Vec<&'static str>,
}

impl S3DenialReasons {
    pub fn with_explicit_opt_in(explicit_opt_in: bool) -> Self {
        let mut reasons = Self {
            items: Vec::with_capacity(S3_CAPTURE_REASON_BOUND),
        };
        if !explicit_opt_in {
            reasons.push("missing-explicit-opt-in");
        }
        reasons
    }

    pub fn push(&mut self, reason: &'static str) {
        self.items.push(reason);
    }

    pub fn into_sorted_vec(mut self) -> Vec<&'static str> {
        self.items.sort_unstable();
        self.items.dedup();
        self.items
    }
}

pub fn s3_initial_denial_reasons(explicit_opt_in: bool) -> S3DenialReasons {
    S3DenialReasons::with_explicit_opt_in(explicit_opt_in)
}

pub fn push_s3_policy_identity_reasons(
    policy: &serde_json::Value,
    reasons: &mut S3DenialReasons,
) -> Result<()> {
    debug_assert!(policy.is_object());

    if policy["policy_version"] != S3_CAPTURE_POLICY_SCHEMA {
        reasons.push("bad-policy-schema");
    }
    if policy["connector_id"] != "s3-object-store" {
        reasons.push("bad-connector-id");
    }
    if !s3_safe_serialized(policy) {
        reasons.push("raw-authority-or-namespace-material");
    }
    Ok(())
}

pub fn push_s3_policy_shape_reasons(
    policy: &serde_json::Value,
    reasons: &mut S3DenialReasons,
) -> Result<()> {
    debug_assert!(policy.is_object());

    for key in [
        "target",
        "authority",
        "namespace_policy",
        "capture_bounds",
        "redaction_policy",
        "approvals",
    ] {
        if policy
            .get(key)
            .and_then(serde_json::Value::as_object)
            .is_none()
        {
            reasons.push("malformed-policy");
            break;
        }
    }
    Ok(())
}

pub fn push_s3_namespace_reasons(
    policy: &serde_json::Value,
    reasons: &mut S3DenialReasons,
) -> Result<()> {
    debug_assert!(policy.is_object());

    let Some(namespace_policy) = policy
        .get("namespace_policy")
        .and_then(serde_json::Value::as_object)
    else {
        return Ok(());
    };
    for key in [
        "allow_root_scan",
        "allow_unrestricted_listing",
        "allow_arbitrary_prefixes",
        "allow_object_payload_capture",
    ] {
        if optional_false(namespace_policy, key) {
            reasons.push("unsupported-broad-scan");
            break;
        }
    }
    Ok(())
}

pub fn push_s3_adjacent_reasons(policy: &serde_json::Value, reasons: &mut S3DenialReasons) {
    debug_assert!(policy.is_object());

    for key in [
        "adjacent_capabilities",
        "data_lake_catalog",
        "public_production_claim",
        "sla_claim",
    ] {
        if policy.get(key).is_some() {
            reasons.push("unsupported-adjacent-capability");
            break;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3CaptureBounds {
    allowed_families: Vec<String>,
    max_objects: u64,
    max_bytes: u64,
}

pub fn s3_capture_bounds(
    policy: &serde_json::Value,
    reasons: &mut S3DenialReasons,
) -> Result<S3CaptureBounds> {
    debug_assert!(policy.is_object());

    let Some(bounds) = policy.get("capture_bounds") else {
        return Ok(S3CaptureBounds {
            allowed_families: Vec::new(),
            max_objects: 0,
            max_bytes: 0,
        });
    };
    let (max_objects, max_bytes) = s3_capture_limits(bounds, reasons)?;
    let allowed_families = s3_allowed_families(bounds, reasons)?;
    Ok(S3CaptureBounds {
        allowed_families,
        max_objects,
        max_bytes,
    })
}

pub fn s3_capture_limits(
    bounds: &serde_json::Value,
    reasons: &mut S3DenialReasons,
) -> Result<(u64, u64)> {
    match (
        require_positive_u64(bounds, "max_objects"),
        require_positive_u64(bounds, "max_bytes"),
    ) {
        (Ok(objects), Ok(bytes)) => Ok((objects, bytes)),
        _ => {
            reasons.push("malformed-capture-bounds");
            Ok((0, 0))
        }
    }
}

pub fn s3_allowed_families(
    bounds: &serde_json::Value,
    reasons: &mut S3DenialReasons,
) -> Result<Vec<String>> {
    debug_assert!(bounds.is_object());
    debug_assert!(!S3_REQUIRED_ARTIFACT_FAMILIES.is_empty());

    let Some(families) = bounds
        .get("allowed_families")
        .and_then(serde_json::Value::as_array)
    else {
        reasons.push("missing-evidence-family");
        return Ok(Vec::new());
    };
    let mut allowed_families = Vec::with_capacity(S3_REQUIRED_ARTIFACT_FAMILIES.len());
    for family in families {
        let Some(family) = family.as_str() else {
            reasons.push("unsupported-evidence-family");
            continue;
        };
        if S3_REQUIRED_ARTIFACT_FAMILIES.contains(&family) {
            allowed_families.push(family.to_owned());
        } else {
            reasons.push("unsupported-evidence-family");
        }
    }
    if allowed_families.is_empty() {
        reasons.push("missing-evidence-family");
    }
    Ok(allowed_families)
}

pub fn s3_capture_plan_from_reasons(
    reasons: S3DenialReasons,
    bounds: S3CaptureBounds,
) -> S3CapturePlan {
    let reasons = reasons.into_sorted_vec();
    if reasons.is_empty() {
        S3CapturePlan::Approved {
            client_effects_allowed: true,
            allowed_families: bounds.allowed_families,
            max_objects: bounds.max_objects,
            max_bytes: bounds.max_bytes,
        }
    } else {
        S3CapturePlan::Denied {
            client_effects_allowed: false,
            reasons,
        }
    }
}
