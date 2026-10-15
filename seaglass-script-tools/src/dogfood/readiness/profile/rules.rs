use super::*;
use std::os::unix::fs::PermissionsExt;

struct GateCheck<'a> {
    repo_root: &'a std::path::Path,
    name: &'a str,
    gate: &'a str,
    supported: bool,
}

pub(super) fn manifest(repo_root: &std::path::Path, manifest: &Manifest) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!manifest.profiles.is_empty());

    let profile_names = manifest
        .profiles
        .keys()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let required = REQUIRED_PROFILES
        .iter()
        .map(|name| (*name).to_string())
        .collect::<std::collections::BTreeSet<_>>();
    let missing = required
        .difference(&profile_names)
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(Error::MissingProfiles { missing });
    }

    for key in REQUIRED_RULES {
        if manifest.support_claim_rules.get(*key) != Some(&true) {
            return Err(Error::MissingSupportRule { key });
        }
    }

    for (name, entry) in &manifest.profiles {
        validate_entry(repo_root, name, entry)?;
    }
    Ok(())
}

fn validate_entry(repo_root: &std::path::Path, name: &str, entry: &Entry) -> Result<()> {
    debug_assert!(!name.is_empty());
    debug_assert!(!entry.status.is_empty());

    if !matches!(
        entry.status.as_str(),
        "supported" | "blocked-until-evidence" | "unsupported-fail-closed"
    ) {
        return Err(Error::InvalidStatus {
            name: name.to_string(),
            status: entry.status.clone(),
        });
    }
    if entry.surfaces.is_empty() || entry.surfaces.iter().any(String::is_empty) {
        return Err(Error::InvalidSurfaces {
            name: name.to_string(),
        });
    }
    if entry.required_by_default && name != "default-local" {
        return Err(Error::InvalidRequiredByDefault {
            name: name.to_string(),
        });
    }

    if entry.status == "supported" {
        let gate = entry
            .gate
            .as_ref()
            .ok_or_else(|| Error::SupportedMissingGate {
                name: name.to_string(),
            })?;
        if entry.blocker_gate.is_some() {
            return Err(Error::SupportedHasBlocker {
                name: name.to_string(),
            });
        }
        if !entry.required_by_default {
            optional_metadata(name, entry)?;
        }
        validate_gate(GateCheck {
            repo_root,
            name,
            gate,
            supported: true,
        })?;
    } else {
        if entry.gate.is_some() {
            return Err(Error::NonSupportedHasGate {
                name: name.to_string(),
            });
        }
        if let Some(blocker) = &entry.blocker_gate {
            validate_gate(GateCheck {
                repo_root,
                name,
                gate: blocker,
                supported: false,
            })?;
        }
    }
    Ok(())
}

fn optional_metadata(name: &str, entry: &Entry) -> Result<()> {
    debug_assert!(!name.is_empty());
    debug_assert_eq!(entry.status, "supported");

    let classification =
        entry
            .classification
            .as_deref()
            .ok_or_else(|| Error::OptionalMissingClassification {
                name: name.to_string(),
            })?;
    if !OPTIONAL_PROFILE_CLASSIFICATIONS.contains(&classification) {
        return Err(Error::OptionalInvalidClassification {
            name: name.to_string(),
            classification: classification.to_string(),
        });
    }
    if entry
        .owner
        .as_deref()
        .is_none_or(|owner| owner.trim().is_empty())
    {
        return Err(Error::OptionalMissingOwner {
            name: name.to_string(),
        });
    }
    if entry
        .rationale
        .as_deref()
        .is_none_or(|rationale| rationale.trim().is_empty())
    {
        return Err(Error::OptionalMissingRationale {
            name: name.to_string(),
        });
    }
    if entry.evidence_freshness.as_deref() != Some(OPTIONAL_EVIDENCE_FRESHNESS) {
        return Err(Error::OptionalMissingFreshness {
            name: name.to_string(),
            expected: OPTIONAL_EVIDENCE_FRESHNESS,
        });
    }
    Ok(())
}

fn validate_gate(check: GateCheck<'_>) -> Result<()> {
    debug_assert!(!check.repo_root.as_os_str().is_empty());
    debug_assert!(!check.name.is_empty());
    debug_assert!(!check.gate.is_empty());

    let path = check.repo_root.join(check.gate);
    if !path.exists() {
        return if check.supported {
            Err(Error::SupportedGateMissing {
                name: check.name.to_string(),
                gate: check.gate.to_string(),
            })
        } else {
            Err(Error::BlockerGateMissing {
                name: check.name.to_string(),
                gate: check.gate.to_string(),
            })
        };
    }
    if check.gate.starts_with("scripts/")
        && path
            .metadata()
            .map(|metadata| metadata.permissions().mode() & 0o111 == 0)
            .unwrap_or(true)
    {
        return if check.supported {
            Err(Error::SupportedGateNotExecutable {
                name: check.name.to_string(),
                gate: check.gate.to_string(),
            })
        } else {
            Err(Error::BlockerGateNotExecutable {
                name: check.name.to_string(),
                gate: check.gate.to_string(),
            })
        };
    }
    Ok(())
}

pub(super) fn typed_profiles(profile_set: &TypedProfileSet) -> Result<()> {
    debug_assert!(!profile_set.profiles.is_empty());

    for profile in &profile_set.profiles {
        validate_typed_profile(profile)?;
    }

    let profile_names = profile_set
        .profiles
        .iter()
        .map(|profile| profile.name.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let required = REQUIRED_TYPED_PROFILES
        .iter()
        .map(|name| (*name).to_string())
        .collect::<std::collections::BTreeSet<_>>();
    let missing = required
        .difference(&profile_names)
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(Error::MissingTypedProfiles { missing });
    }
    Ok(())
}

fn validate_typed_profile(profile: &TypedProfile) -> Result<()> {
    require_non_empty_field(&profile.name, &profile.name, "name")?;
    require_non_empty_field(&profile.name, &profile.purpose, "purpose")?;
    require_non_empty_field(&profile.name, &profile.environment, "environment")?;
    require_non_empty_field(&profile.name, &profile.failure_handoff, "failure_handoff")?;
    require_non_empty_array(&profile.name, "required_rails", &profile.required_rails)?;
    require_non_empty_array(&profile.name, "gate_classes", &profile.gate_classes)?;
    require_non_empty_array(&profile.name, "evidence_roots", &profile.evidence_roots)?;
    require_non_empty_array(&profile.name, "exclusions", &profile.exclusions)?;
    require_string_array_entries(&profile.name, "optional_rails", &profile.optional_rails)?;

    if profile.default_local && profile.name != LOCAL_TYPED_PROFILE {
        return Err(Error::InvalidTypedDefaultLocal {
            name: profile.name.clone(),
        });
    }
    if profile.name == LOCAL_TYPED_PROFILE && !profile.default_local {
        return Err(Error::MissingTypedDefaultLocal);
    }

    if profile.name == LIVE_EXTERNAL_TYPED_PROFILE {
        validate_live_external_profile(profile)?;
    } else if !profile.live_connector_scope.is_empty() {
        return Err(Error::InvalidTypedLiveScope {
            name: profile.name.clone(),
        });
    }

    if profile.name == RELEASE_TYPED_PROFILE {
        if !profile.release_handoff {
            return Err(Error::MissingTypedReleaseHandoff);
        }
    } else if profile.release_handoff {
        return Err(Error::InvalidTypedReleaseHandoff {
            name: profile.name.clone(),
        });
    }

    Ok(())
}

fn require_non_empty_field(name: &str, value: &str, field: &'static str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(Error::InvalidTypedProfileField {
            name: name.to_string(),
            field,
        });
    }
    Ok(())
}

fn require_non_empty_array(name: &str, field: &'static str, values: &[String]) -> Result<()> {
    if values.is_empty() || values.iter().any(|value| value.trim().is_empty()) {
        return Err(Error::InvalidTypedProfileField {
            name: name.to_string(),
            field,
        });
    }
    Ok(())
}

fn require_string_array_entries(name: &str, field: &'static str, values: &[String]) -> Result<()> {
    if values.iter().any(|value| value.trim().is_empty()) {
        return Err(Error::InvalidTypedProfileField {
            name: name.to_string(),
            field,
        });
    }
    Ok(())
}

fn validate_live_external_profile(profile: &TypedProfile) -> Result<()> {
    for &connector in REQUIRED_LIVE_CONNECTORS {
        if !profile
            .live_connector_scope
            .iter()
            .any(|candidate| candidate == connector)
        {
            return Err(Error::MissingTypedLiveConnector { connector });
        }
    }

    for &token in LIVE_SUBSTITUTION_TOKENS {
        if typed_profile_contains_substitution(profile, token) {
            return Err(Error::InvalidTypedLiveSubstitution { token });
        }
    }
    Ok(())
}

fn typed_profile_contains_substitution(profile: &TypedProfile, token: &str) -> bool {
    profile
        .required_rails
        .iter()
        .any(|value| value.contains(token))
        || profile
            .gate_classes
            .iter()
            .any(|value| value.contains(token))
        || profile
            .evidence_roots
            .iter()
            .any(|value| value.contains(token))
}

pub(super) fn support_doc(repo_root: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!SUPPORT_PHRASES.is_empty());

    let surface_doc_text =
        std::fs::read_to_string(repo_root.join(SUPPORT_PATH)).map_err(|source| {
            Error::ReadFile {
                path: SUPPORT_PATH,
                source,
            }
        })?;
    for phrase in SUPPORT_PHRASES {
        if !surface_doc_text.contains(phrase) {
            return Err(Error::SupportMissingPhrase { phrase });
        }
    }
    if !surface_doc_text.contains("docs/dogfood-readiness-profiles.json") {
        return Err(Error::SupportMissingManifestLink);
    }
    if !surface_doc_text.contains("public-production` profile remains `unsupported-fail-closed`") {
        return Err(Error::SupportMissingPublicProductionRule);
    }
    if !surface_doc_text.contains("p2p-networking` profile is supported only for the bounded") {
        return Err(Error::SupportMissingP2pRule);
    }
    Ok(())
}

pub(super) fn format_list(manifest: &Manifest) -> Vec<String> {
    manifest
        .profiles
        .iter()
        .map(|(name, info)| format!("{}: {} ({})", name, info.status, info.surfaces.join(", ")))
        .collect()
}
