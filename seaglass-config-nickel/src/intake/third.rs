#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_SELECTED_CUSTOMS_CANDIDATES: usize = 2;
    const EXPECTED_STABLE_DIAGNOSTICS: usize = 6;
    const MAX_INLINE_CUSTOMS_DIAGNOSTIC_BYTES: usize = 96;

    // r[verify plugin-system.bounded-customs-diagnostics.scenario.strict-gate]
    #[test]
    fn customs_diagnostic_inline_size_stays_bounded() {
        let actual_bytes = std::mem::size_of::<CustomsDiagnostic>();

        assert!(
            actual_bytes <= MAX_INLINE_CUSTOMS_DIAGNOSTIC_BYTES,
            "CustomsDiagnostic uses {actual_bytes} inline bytes; maximum is {MAX_INLINE_CUSTOMS_DIAGNOSTIC_BYTES}"
        );
    }

    #[test]
    fn selected_customs_candidates_are_admitted_in_stable_order() {
        let admissions = validate_customs_candidates(&selected_customs_candidates())
            .expect("selected customs candidates should validate");

        assert_eq!(EXPECTED_SELECTED_CUSTOMS_CANDIDATES, admissions.len());
        assert_eq!("nickel-export-manifest", admissions[0].artifact_id);
        assert_eq!("schema-catalog-index", admissions[1].artifact_id);
    }

    #[test]
    fn stable_diagnostics_are_redacted_and_reviewable() {
        let diagnostics = stable_customs_diagnostics();

        assert_eq!(EXPECTED_STABLE_DIAGNOSTICS, diagnostics.len());
        for diagnostic in diagnostics {
            assert!(!diagnostic.artifact_id.is_empty());
            assert!(!diagnostic.artifact_class.is_empty());
            assert!(!diagnostic.rule.is_empty());
            assert!(!diagnostic.contract_family.is_empty());
            assert!(!diagnostic.fixture_path.is_empty());
            assert!(!diagnostic.remediation.is_empty());
            assert!(!diagnostic.fixture_path.contains("secret"));
        }
    }

    // r[verify plugin-system.bounded-customs-diagnostics.scenario.compatibility]
    #[test]
    fn missing_metadata_is_rejected_with_complete_diagnostic() {
        let bad = CustomsCandidateFacts {
            owner: "",
            ..selected_customs_candidates()[0]
        };

        let err = validate_customs_candidates(&[bad]).unwrap_err();

        assert_eq!("nickel-export-manifest", err.artifact_id);
        assert_eq!(CLASS_RAIL_MANIFEST, err.artifact_class);
        assert_eq!("owner", err.rule);
        assert_eq!("nickel-export-artifacts", err.contract_family);
        assert_eq!("docs/nickel-export-artifacts.ncl", err.fixture_path);
        assert_eq!("fill required customs metadata", err.remediation);
    }

    #[test]
    fn unsupported_import_scope_is_rejected() {
        let bad = CustomsCandidateFacts {
            allowed_import_scope: "network",
            ..selected_customs_candidates()[0]
        };

        let err = validate_customs_candidates(&[bad]).unwrap_err();

        assert_eq!("allowed_import_scope", err.rule);
        assert!(err.remediation.contains("repository-relative"));
    }

    #[test]
    fn oversized_payload_is_rejected() {
        let bad = CustomsCandidateFacts {
            declared_size_bytes: MAX_SELECTED_ARTIFACT_SIZE_BYTES.saturating_add(1),
            ..selected_customs_candidates()[0]
        };

        let err = validate_customs_candidates(&[bad]).unwrap_err();

        assert_eq!("declared_size_bytes", err.rule);
    }

    #[test]
    fn secret_or_authority_material_is_rejected() {
        let bad = CustomsCandidateFacts {
            contains_secret_or_authority_material: true,
            ..selected_customs_candidates()[0]
        };

        let err = validate_customs_candidates(&[bad]).unwrap_err();

        assert_eq!("secret_or_authority_material", err.rule);
    }

    #[test]
    fn missing_freshness_job_is_rejected() {
        let bad = CustomsCandidateFacts {
            freshness_job: None,
            ..selected_customs_candidates()[0]
        };

        let err = validate_customs_candidates(&[bad]).unwrap_err();

        assert_eq!("freshness_job", err.rule);
    }
}
