/// Shared accessibility/keyboard browser dogfood contract.
#[must_use]
pub fn dogfood_ui_accessibility_keyboard_contract() -> DogfoodUiAccessibilityContract {
    DogfoodUiAccessibilityContract {
        rows: vec![
            DogfoodUiAccessibilityRow {
                id: "file-menu-keyboard".to_string(),
                surface: "file menu".to_string(),
                keyboard_path: "Tab to File menu, Enter opens, Escape closes".to_string(),
                selector_or_label: "[data-testid=\"file-menu\"]".to_string(),
                expected_focus_behavior: "focus returns to menu trigger after Escape".to_string(),
                escape_recovers: true,
            },
            DogfoodUiAccessibilityRow {
                id: "command-palette-keyboard".to_string(),
                surface: "command palette".to_string(),
                keyboard_path: "Ctrl+/ opens, text entry filters, Escape closes".to_string(),
                selector_or_label: "[data-testid=\"command-palette-input\"]".to_string(),
                expected_focus_behavior: "palette input receives focus while open".to_string(),
                escape_recovers: true,
            },
            DogfoodUiAccessibilityRow {
                id: "dialog-overlay-keyboard".to_string(),
                surface: "dialogs and overlays".to_string(),
                keyboard_path: "Tab stays in overlay controls, Escape dismisses".to_string(),
                selector_or_label: "role=dialog aria-modal=true".to_string(),
                expected_focus_behavior: "focus does not fall through to hidden page controls"
                    .to_string(),
                escape_recovers: true,
            },
            DogfoodUiAccessibilityRow {
                id: "primary-workflow-buttons".to_string(),
                surface: "primary workflow buttons".to_string(),
                keyboard_path: "Tab reaches primary action, Enter or Space activates".to_string(),
                selector_or_label: "button aria-label or visible label".to_string(),
                expected_focus_behavior: "focus indicator remains on the active workflow control"
                    .to_string(),
                escape_recovers: false,
            },
        ],
        unsupported_surfaces: vec![
            "full WCAG certification".to_string(),
            "screen-reader vendor matrix".to_string(),
            "mobile assistive-technology matrix".to_string(),
        ],
    }
}

/// Shared persistence/migration browser dogfood contract.
#[must_use]
pub fn dogfood_ui_persistence_migration_contract() -> DogfoodUiPersistenceContract {
    DogfoodUiPersistenceContract {
        rows: dogfood_ui_persistence_rows(),
        unsupported_surfaces: dogfood_ui_persistence_unsupported_surfaces(),
    }
}

fn dogfood_ui_persistence_rows() -> Vec<DogfoodUiPersistenceRow> {
    vec![
        DogfoodUiPersistenceRow {
            id: "reload-restores-nodes".to_string(),
            payload: "current browser save payload".to_string(),
            restored_state: vec![
                "input node: dogfood fixture CSV".to_string(),
                "transform node: uppercase-name".to_string(),
                "output node: preview table".to_string(),
            ],
            expected_result: "reload restores exact node ids, labels, and positions".to_string(),
            preserves_pipeline: true,
        },
        DogfoodUiPersistenceRow {
            id: "reload-restores-edges".to_string(),
            payload: "current browser save payload".to_string(),
            restored_state: vec![
                "edge input->transform".to_string(),
                "edge transform->output".to_string(),
            ],
            expected_result: "reload restores exact edge endpoints and ordering".to_string(),
            preserves_pipeline: true,
        },
        DogfoodUiPersistenceRow {
            id: "reload-restores-transforms".to_string(),
            payload: "current browser save payload".to_string(),
            restored_state: vec![
                "transform type: uppercase".to_string(),
                "target column: name".to_string(),
                "validation status: ready".to_string(),
            ],
            expected_result: "reload restores transform configuration before run".to_string(),
            preserves_pipeline: true,
        },
        DogfoodUiPersistenceRow {
            id: "reload-restores-output-state".to_string(),
            payload: "current browser save payload with output preview".to_string(),
            restored_state: vec![
                "output columns: id,name".to_string(),
                "output preview includes ADA".to_string(),
                "last run status: succeeded".to_string(),
            ],
            expected_result: "reload restores UI-visible output preview and run status".to_string(),
            preserves_pipeline: true,
        },
        DogfoodUiPersistenceRow {
            id: "stale-payload-migrates".to_string(),
            payload: "stale v0 browser save payload".to_string(),
            restored_state: vec![
                "legacy input node migrated".to_string(),
                "missing layout fields defaulted deterministically".to_string(),
            ],
            expected_result: "stale payload migrates without dropping supported graph state"
                .to_string(),
            preserves_pipeline: true,
        },
        DogfoodUiPersistenceRow {
            id: "malformed-payload-fails-closed".to_string(),
            payload: "malformed saved browser payload".to_string(),
            restored_state: vec!["previous in-memory pipeline remains active".to_string()],
            expected_result: "malformed saved payload is rejected before mutation".to_string(),
            preserves_pipeline: true,
        },
    ]
}

fn dogfood_ui_persistence_unsupported_surfaces() -> Vec<String> {
    vec![
        "cross-browser storage quota guarantees".to_string(),
        "cloud sync or multi-device persistence".to_string(),
        "public-production data migration readiness".to_string(),
    ]
}
