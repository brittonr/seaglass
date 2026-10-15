    use super::*;

    #[test]
    fn testid_selector_js_contains_escape_replacements() {
        let sel = testid_selector_js("id");
        assert!(
            sel.contains(".replace("),
            "should contain replace calls: {sel}"
        );
        assert!(sel.contains(r#"/\"#), "should have backslash regex: {sel}");
        assert!(
            sel.contains(r#"/"/g"#),
            "should have double-quote regex: {sel}"
        );
    }

    #[test]
    fn testid_selector_js_produces_quoted_attribute_selector() {
        let sel = testid_selector_js("id");
        assert!(
            sel.starts_with("'[data-testid=\""),
            "should start with quoted attribute selector: {sel}"
        );
        assert!(
            sel.ends_with("\"]'"),
            "should end with quoted attribute selector: {sel}"
        );
    }

    #[test]
    fn testid_selector_js_variable_name_is_interpolated() {
        let sel_id = testid_selector_js("id");
        let sel_name = testid_selector_js("myVar");
        assert!(
            sel_id.contains("id.replace("),
            "should use 'id' as variable: {sel_id}"
        );
        assert!(
            sel_name.contains("myVar.replace("),
            "should use 'myVar' as variable: {sel_name}"
        );
    }

    #[test]
    fn local_storage_script_json_escapes_inputs() {
        let script = local_storage_set_item_script(StorageEntry {
            key: "a\"b",
            value: "c\\d",
        });
        assert!(script.contains("localStorage.setItem("));
        assert!(script.contains("\\\""), "expected escaped quote: {script}");
        assert!(
            script.contains("\\\\"),
            "expected escaped backslash: {script}"
        );
    }

    #[test]
    fn data_table_visible_script_checks_every_supported_table_shell() {
        let script = data_table_visible_script();
        assert!(script.contains(DATA_TABLE_VISIBLE_TEST_ID));
        assert!(script.contains(DATA_TABLES_VISIBLE_TEST_ID));
        assert!(script.contains(VIRTUAL_TABLE_VISIBLE_TEST_ID));
        assert!(script.contains("getBoundingClientRect"));
    }

    #[test]
    fn data_table_view_activation_script_reports_click_or_missing() {
        let script = data_table_view_activation_script();
        assert!(script.contains(DATA_TABLE_TAB_TEST_ID));
        assert!(script.contains(DATA_TABLE_VIEW_ALREADY_VISIBLE));
        assert!(script.contains(DATA_TABLE_VIEW_ACTIVATION_CLICKED));
        assert!(script.contains(DATA_TABLE_VIEW_ACTIVATION_MISSING));
        assert!(script.contains("tab.click()"));
    }

    #[test]
    fn app_idle_state_script_uses_shared_test_namespace() {
        let script = app_idle_state_script();
        assert!(script.contains("__SEAGLASS_TEST__"));
        assert!(script.contains("idleState"));
        assert!(script.contains("missing app idle test hook"));
    }

    #[test]
    fn app_state_reset_script_uses_shared_test_namespace() {
        let script = app_state_reset_script();
        assert!(script.contains("__SEAGLASS_TEST__"));
        assert!(script.contains("resetState"));
        assert!(script.contains("missing app state reset test hook"));
    }

    #[test]
    fn app_state_snapshot_script_uses_shared_test_namespace() {
        let script = app_state_snapshot_script();
        assert!(script.contains("__SEAGLASS_TEST__"));
        assert!(script.contains("appState"));
        assert!(script.contains("missing app state test hook"));
    }

    #[test]
    fn app_readiness_snapshot_script_uses_shared_test_namespace() {
        let script = app_readiness_snapshot_script();
        assert!(script.contains("__SEAGLASS_TEST__"));
        assert!(script.contains("readinessState"));
        assert!(script.contains("missing app readiness test hook"));
    }
