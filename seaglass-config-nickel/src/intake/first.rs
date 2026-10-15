const SUPPORT_METADATA_ONLY: &str = "metadata-only";
const SUPPORT_DEFAULT_LOCAL: &str = "default-local";
const CLASS_GENERATED_CONTRACT: &str = "generated-contract";
const CLASS_RAIL_MANIFEST: &str = "rail-manifest";
const IMPORT_SCOPE_NONE: &str = "none";
const IMPORT_SCOPE_REPO_RELATIVE: &str = "repo-relative";
const MAX_SELECTED_ARTIFACT_SIZE_BYTES: u64 = 64 * 1024;
const SCHEMA_CATALOG_ARTIFACT_SIZE_BYTES: u64 = 3_230;
const EXPORT_MANIFEST_ARTIFACT_SIZE_BYTES: u64 = 1_113;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomsCandidateFacts {
    pub artifact_id: &'static str,
    pub artifact_class: &'static str,
    pub artifact_path: &'static str,
    pub owner: &'static str,
    pub support_label: &'static str,
    pub contract_family: &'static str,
    pub allowed_import_scope: &'static str,
    pub positive_examples: &'static [&'static str],
    pub negative_examples: &'static [&'static str],
    pub evidence_paths: &'static [&'static str],
    pub runtime_support_boundary: &'static str,
    pub failure_handoff: &'static str,
    pub declared_size_bytes: u64,
    pub contains_secret_or_authority_material: bool,
    pub freshness_job: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomsAdmission {
    pub artifact_id: String,
    pub artifact_class: String,
    pub support_label: String,
    pub contract_family: String,
}

// r[impl plugin-system.bounded-customs-diagnostics]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomsDiagnostic {
    pub artifact_id: &'static str,
    pub artifact_class: &'static str,
    pub rule: &'static str,
    pub contract_family: &'static str,
    pub fixture_path: &'static str,
    pub remediation: &'static str,
}

pub fn selected_customs_candidates() -> Vec<CustomsCandidateFacts> {
    vec![
        CustomsCandidateFacts {
            artifact_id: "nickel-export-manifest",
            artifact_class: CLASS_RAIL_MANIFEST,
            artifact_path: "docs/nickel-export-artifacts.ncl",
            owner: "nickel export artifact rail",
            support_label: SUPPORT_DEFAULT_LOCAL,
            contract_family: "nickel-export-artifacts",
            allowed_import_scope: IMPORT_SCOPE_REPO_RELATIVE,
            positive_examples: &["docs/nickel-export-artifacts.ncl"],
            negative_examples: &[
                "docs/fixtures/nickel-export-artifacts/negative/unsupported-format.ncl",
            ],
            evidence_paths: &[
                ".cairn/archive/2026-07-04-add-nickel-export-artifact-rail/evidence/export-negative-fixtures.txt",
            ],
            runtime_support_boundary: "Passing customs validates local metadata and freshness only; no public plugin hosting or live connector support is claimed.",
            failure_handoff: "Run scripts/check-nickel-export-artifacts.sh before promotion.",
            declared_size_bytes: EXPORT_MANIFEST_ARTIFACT_SIZE_BYTES,
            contains_secret_or_authority_material: false,
            freshness_job: Some("schema-catalog-index"),
        },
        CustomsCandidateFacts {
            artifact_id: "schema-catalog-index",
            artifact_class: CLASS_GENERATED_CONTRACT,
            artifact_path: "seaglass-config-nickel/src/contracts/generated/schema-catalog.ncl",
            owner: "seaglass-config-nickel schema catalog",
            support_label: SUPPORT_METADATA_ONLY,
            contract_family: "schema-catalog",
            allowed_import_scope: IMPORT_SCOPE_NONE,
            positive_examples: &[
                "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/execution-receipt.json",
            ],
            negative_examples: &["seaglass-config-nickel/src/publication.rs"],
            evidence_paths: &[
                ".cairn/archive/2026-07-04-adopt-schema-backed-nickel-contract-catalog/evidence/catalog-fixtures.txt",
            ],
            runtime_support_boundary: "Passing customs admits generated metadata only and does not imply external plugin runtime support.",
            failure_handoff: "Run scripts/check-nickel-artifact-customs.sh and inspect schema-catalog evidence before promotion.",
            declared_size_bytes: SCHEMA_CATALOG_ARTIFACT_SIZE_BYTES,
            contains_secret_or_authority_material: false,
            freshness_job: Some("schema-catalog-index"),
        },
    ]
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
pub fn validate_customs_candidates(
    candidates: &[CustomsCandidateFacts],
) -> Result<Vec<CustomsAdmission>, CustomsDiagnostic> {
    let mut sorted = candidates.to_vec();
    sorted.sort_by_key(|candidate| candidate.artifact_id);
    let mut admissions = Vec::with_capacity(sorted.len());
    let mut previous_id: Option<&str> = None;
    for candidate in &sorted {
        if let Some(previous) = previous_id {
            if previous == candidate.artifact_id {
                return Err(diagnostic(
                    candidate,
                    CustomsRule("artifact_id"),
                    FixturePath(candidate.artifact_path),
                    Remediation("use a unique artifact id"),
                ));
            }
        }
        validate_customs_candidate(candidate)?;
        admissions.push(CustomsAdmission {
            artifact_id: candidate.artifact_id.to_string(),
            artifact_class: candidate.artifact_class.to_string(),
            support_label: candidate.support_label.to_string(),
            contract_family: candidate.contract_family.to_string(),
        });
        previous_id = Some(candidate.artifact_id);
    }
    Ok(admissions)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
pub fn stable_customs_diagnostics() -> Vec<CustomsDiagnostic> {
    let invalid_cases = [
        CustomsCandidateFacts {
            owner: "",
            ..selected_customs_candidates()[0]
        },
        CustomsCandidateFacts {
            support_label: "public-production",
            ..selected_customs_candidates()[0]
        },
        CustomsCandidateFacts {
            allowed_import_scope: "network",
            ..selected_customs_candidates()[0]
        },
        CustomsCandidateFacts {
            declared_size_bytes: MAX_SELECTED_ARTIFACT_SIZE_BYTES.saturating_add(1),
            ..selected_customs_candidates()[0]
        },
        CustomsCandidateFacts {
            contains_secret_or_authority_material: true,
            ..selected_customs_candidates()[0]
        },
        CustomsCandidateFacts {
            evidence_paths: &[],
            ..selected_customs_candidates()[0]
        },
    ];
    invalid_cases
        .iter()
        .filter_map(|candidate| validate_customs_candidate(candidate).err())
        .collect()
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_customs_candidate(candidate: &CustomsCandidateFacts) -> Result<(), CustomsDiagnostic> {
    let fixture_path = FixturePath(candidate.artifact_path);
    for (value, rule) in [
        (candidate.artifact_id, "artifact_id"),
        (candidate.artifact_path, "artifact_path"),
        (candidate.owner, "owner"),
        (candidate.contract_family, "contract_family"),
        (candidate.runtime_support_boundary, "runtime_support_boundary"),
        (candidate.failure_handoff, "failure_handoff"),
    ] {
        reject_blank(candidate, value, CustomsRule(rule), fixture_path)?;
    }
    reject_unsafe_repo_path(
        candidate,
        candidate.artifact_path,
        CustomsRule("artifact_path"),
    )?;
    reject_unsupported_class(candidate)?;
    reject_unsupported_support_label(candidate)?;
    reject_unsupported_import_scope(candidate)?;
    reject_empty_paths(
        candidate,
        candidate.positive_examples,
        CustomsRule("positive_examples"),
    )?;
    reject_empty_paths(
        candidate,
        candidate.negative_examples,
        CustomsRule("negative_examples"),
    )?;
    reject_empty_paths(
        candidate,
        candidate.evidence_paths,
        CustomsRule("evidence_paths"),
    )?;
    reject_oversized_artifact(candidate)?;
    reject_secret_or_authority_material(candidate)?;
    reject_missing_freshness_job(candidate)?;
    Ok(())
}
