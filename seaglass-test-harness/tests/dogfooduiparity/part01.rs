const UNSUPPORTED_HOST_EXPORT: &str = "host-filesystem export";
const UNSUPPORTED_PRODUCTION: &str = "public production";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct DogfoodUiJourneyRow {
    id: &'static str,
    contract_step: &'static str,
    evidence_marker: &'static str,
}

const DOGFOOD_UI_JOURNEY_MATRIX: &[DogfoodUiJourneyRow] = &[
    DogfoodUiJourneyRow {
        id: "import",
        contract_step: "open shared dogfood fixture",
        evidence_marker: "basic-uppercase",
    },
    DogfoodUiJourneyRow {
        id: "validation",
        contract_step: "inspect validation status",
        evidence_marker: "validation",
    },
    DogfoodUiJourneyRow {
        id: "transform-run",
        contract_step: "run supported transform",
        evidence_marker: "ALICE",
    },
    DogfoodUiJourneyRow {
        id: "output-inspect",
        contract_step: "inspect transformed output",
        evidence_marker: "name",
    },
    DogfoodUiJourneyRow {
        id: "evidence-handoff",
        contract_step: "capture browser evidence artifact",
        evidence_marker: "screenshot",
    },
    DogfoodUiJourneyRow {
        id: "persistence-reload",
        contract_step: "reload persisted state",
        evidence_marker: "localStorage",
    },
];

#[test]
fn dogfood_ui_contract_is_derived_from_runtime_fixture() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = seaglass_runtime_fixtures::basic_uppercase_fixture();
    let contract = seaglass_runtime_fixtures::dogfood_ui_smoke_contract();

    assert_eq!(contract.runtime_fixture_id, fixture.id);
    seaglass_runtime_fixtures::assert_runtime_observation(&fixture.expected, &contract.native_observation)?;
    assert_eq!(
        contract.validation_failures,
        fixture.expected.validation.failures
    );
    assert!(
        contract.workflow_steps.len() >= 6,
        "browser dogfood workflow must name the full supported path"
    );

    let expected_output = fixture
        .expected
        .output
        .as_ref()
        .ok_or("basic fixture has output")?;
    for column in &expected_output.columns {
        assert!(
            contract
                .expectations
                .iter()
                .any(|expectation| expectation.visible_text == *column),
            "contract should expose runtime output column {column}"
        );
    }
    for row in &expected_output.rows {
        for value in row {
            let text = match value {
                seaglass_runtime_fixtures::FixtureValue::Text(text) => text,
                _ => continue,
            };
            assert!(
                contract
                    .expectations
                    .iter()
                    .any(|expectation| expectation.visible_text == *text),
                "contract should expose runtime output value {text}"
            );
        }
    }
    Ok(())
}

#[test]
fn dogfood_ui_journey_matrix_covers_supported_rows() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_smoke_contract();
    let contract_steps = contract
        .workflow_steps
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let visible_expectations = contract
        .expectations
        .iter()
        .map(|expectation| expectation.visible_text.as_str())
        .collect::<Vec<_>>();

    assert_eq!(
        DOGFOOD_UI_JOURNEY_MATRIX.len(),
        6,
        "journey matrix must keep import, validation, run, inspect, evidence, and persistence rows"
    );
    for row in DOGFOOD_UI_JOURNEY_MATRIX {
        assert!(
            contract_steps.contains(&row.contract_step),
            "journey row {} must map to shared contract step {}",
            row.id,
            row.contract_step
        );
        let is_evidence_found = match row.id {
            "validation" => row.evidence_marker == "validation",
            "evidence-handoff" => row.evidence_marker == "screenshot",
            "persistence-reload" => row.evidence_marker == "localStorage",
            _ => visible_expectations.contains(&row.evidence_marker),
        };
        assert!(
            is_evidence_found,
            "journey row {} must have a contract-bound evidence marker {}",
            row.id, row.evidence_marker
        );
    }
}

#[test]
fn dogfood_ui_journey_matrix_excludes_unsupported_surfaces() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_smoke_contract();
    assert!(
        contract
            .unsupported_browser_differences
            .iter()
            .any(|difference| difference.contains(UNSUPPORTED_HOST_EXPORT)),
        "journey matrix must keep host filesystem export out of browser parity claims"
    );
    assert!(
        !DOGFOOD_UI_JOURNEY_MATRIX
            .iter()
            .any(|row| row.id.contains(UNSUPPORTED_PRODUCTION)
                || row.contract_step.contains(UNSUPPORTED_PRODUCTION)),
        "journey matrix must not include public-production support rows"
    );
}

#[test]
fn dogfood_ui_accessibility_keyboard_contract_covers_required_surfaces() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_accessibility_keyboard_contract();
    let required_ids = [
        "file-menu-keyboard",
        "command-palette-keyboard",
        "dialog-overlay-keyboard",
        "primary-workflow-buttons",
    ];

    assert_eq!(
        contract.rows.len(),
        required_ids.len(),
        "accessibility keyboard rail must cover menus, command palette, dialogs/overlays, and primary workflow buttons"
    );
    for required_id in required_ids {
        let row = contract
            .rows
            .iter()
            .find(|row| row.id == required_id)
            .unwrap_or_else(|| common::fail_test(format!("missing accessibility keyboard row {required_id}")));
        assert!(
            !row.surface.trim().is_empty(),
            "accessibility keyboard row {required_id} must name a UI surface"
        );
        assert!(
            !row.keyboard_path.trim().is_empty(),
            "accessibility keyboard row {required_id} must define the keyboard path"
        );
        assert!(
            !row.selector_or_label.trim().is_empty(),
            "accessibility keyboard row {required_id} must bind to a selector, role, or label"
        );
        assert!(
            !row.expected_focus_behavior.trim().is_empty(),
            "accessibility keyboard row {required_id} must define expected focus behavior"
        );
    }
}

#[test]
fn dogfood_ui_accessibility_keyboard_contract_preserves_boundaries() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_accessibility_keyboard_contract();
    assert!(
        contract.rows.iter().any(|row| row.escape_recovers),
        "keyboard rail must include at least one Escape recovery path"
    );
    assert!(
        contract
            .unsupported_surfaces
            .iter()
            .any(|surface| surface.contains("full WCAG certification")),
        "bounded keyboard rail must not imply full WCAG certification"
    );
    assert!(
        contract
            .unsupported_surfaces
            .iter()
            .any(|surface| surface.contains("screen-reader vendor matrix")),
        "bounded keyboard rail must not imply screen-reader vendor matrix coverage"
    );
    assert!(
        contract.rows.iter().all(|row| {
            !row.surface.contains(UNSUPPORTED_PRODUCTION)
                && !row.keyboard_path.contains(UNSUPPORTED_PRODUCTION)
        }),
        "accessibility keyboard rail must not include public-production support rows"
    );
}
