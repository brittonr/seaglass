use super::*;



    const APPLY_BUTTON_ID: &str = "apply-button";
    const MISSING_BUTTON_ID: &str = "missing-button";
    const CLICK_X: u32 = 12;
    const CLICK_Y: u32 = 34;
    const MENU_ITEM_CLICK_X: u32 = 56;
    const MENU_ITEM_CLICK_Y: u32 = 78;
    const EXPECTED_FAST_SEARCHABLE_SCRIPT_COUNT: usize = 2;
    const SHORT_TIMEOUT: std::time::Duration = crate::wait_profiles::UNIT_ASSERTION;
    const COLUMN_ROW_ID: &str = "integer-to-text-valid-preview";
    const COLUMN_NAME: &str = "age";
    const MIXED_COLUMN_NAME: &str = "name";
    const CURRENT_TYPE: &str = "Integer";
    const TARGET_TYPE: &str = "Text";
    const PREVIEW_TEXT: &str = "full-column value(s) can convert to Text";
    const OPTION_TEST_ID: &str = "type-conversion-option-age-text";
    const FORMAT_TEST_ID: &str = "type-conversion-format-age-date";
    const DIAGNOSTIC_JSON: &str =
        r#"{"ok":false,"missing":["preview:integer-to-text-valid-preview"]}"#;

    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(value) => value,
            Err(error) => panic!("{context}: {error}"),
        }
    }

    fn default_config() -> crate::config::TestConfig {
        must_ok(crate::config::load_test_config(None), "default config")
    }

    async fn mock_harness(driver: crate::drivers::mock::MockDriver) -> crate::harness::WebTestHarness<crate::drivers::mock::MockDriver> {
        must_ok(
            crate::harness::WebTestHarness::new(driver, default_config()).await,
            "mock harness",
        )
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    fn column_conversion_row(
        id: &str,
        column_name: &str,
        preview_text: &str,
        can_apply: bool,
        option_test_id: &str,
        format_test_id: Option<&str>,
    ) -> seaglass_runtime_fixtures::DogfoodUiColumnConversionRow {
        seaglass_runtime_fixtures::DogfoodUiColumnConversionRow {
            id: id.to_owned(),
            column_name: column_name.to_owned(),
            current_type: CURRENT_TYPE.to_owned(),
            target_type: TARGET_TYPE.to_owned(),
            preview_text: preview_text.to_owned(),
            invalid_sample: None,
            can_apply,
            selector_or_test_id: option_test_id.to_owned(),
            format_test_id: format_test_id.map(str::to_owned),
        }
    }

    fn valid_column_conversion_rows() -> Vec<seaglass_runtime_fixtures::DogfoodUiColumnConversionRow> {
        vec![column_conversion_row(
            COLUMN_ROW_ID,
            COLUMN_NAME,
            PREVIEW_TEXT,
            true,
            OPTION_TEST_ID,
            Some(FORMAT_TEST_ID),
        )]
    }

    #[test]
    fn column_conversion_menu_plan_builds_stable_test_ids() {
        let rows = valid_column_conversion_rows();
        let plan = must_ok(column_conversion_menu_plan(&rows), "column conversion plan");

        assert_eq!(plan.column_name, COLUMN_NAME);
        assert_eq!(plan.column_suffix, COLUMN_NAME);
        assert_eq!(plan.trigger_test_id, "column-type-trigger-age");
        assert_eq!(plan.menu_test_id, "type-conversion-menu-age");
        assert_eq!(plan.expectations.len(), 1);
        assert_eq!(plan.expectations[0].row_id, COLUMN_ROW_ID);
        assert_eq!(plan.expectations[0].option_test_id, OPTION_TEST_ID);
        assert_eq!(
            plan.expectations[0].format_test_id.as_deref(),
            Some(FORMAT_TEST_ID)
        );
        assert!(!plan.expectations[0].expected_disabled);
    }

    #[test]
    fn column_conversion_menu_plan_rejects_empty_rows() {
        let error = column_conversion_menu_plan(&[]).expect_err("empty rows must fail closed");

        assert!(matches!(error, ColumnConversionPlanError::EmptyRows));
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
    #[test]
    fn column_conversion_menu_plan_rejects_mixed_columns() {
        let rows = vec![
            column_conversion_row(
                COLUMN_ROW_ID,
                COLUMN_NAME,
                PREVIEW_TEXT,
                true,
                OPTION_TEST_ID,
                None,
            ),
            column_conversion_row(
                "text-to-integer-invalid-preview",
                MIXED_COLUMN_NAME,
                PREVIEW_TEXT,
                false,
                "type-conversion-option-name-integer",
                None,
            ),
        ];
        let error = column_conversion_menu_plan(&rows).expect_err("mixed columns must fail closed");

        assert!(matches!(
            error,
            ColumnConversionPlanError::MixedColumns { .. }
        ));
    }

    #[test]
    fn column_conversion_menu_plan_rejects_empty_preview_text() {
        let rows = vec![column_conversion_row(
            COLUMN_ROW_ID,
            COLUMN_NAME,
            "",
            true,
            OPTION_TEST_ID,
            None,
        )];
        let error = column_conversion_menu_plan(&rows).expect_err("empty preview must fail closed");

        assert!(matches!(
            error,
            ColumnConversionPlanError::EmptyPreviewText { .. }
        ));
    }

    #[tokio::test]
    async fn assert_column_conversion_menu_contract_clicks_and_closes_menu() {
        let driver = crate::drivers::mock::MockDriver::new()
            .with_js_result(format!(r#"{{"x":{CLICK_X},"y":{CLICK_Y}}}"#).as_str())
            .with_js_result("true")
            .with_js_result("true")
            .with_js_result(format!(r#"{{"x":{CLICK_X},"y":{CLICK_Y}}}"#).as_str())
            .with_js_result("true");
        let harness = mock_harness(driver.clone()).await;
        let rows = valid_column_conversion_rows();

        must_ok(
            assert_column_conversion_menu_contract(&harness, &rows, SHORT_TIMEOUT).await,
            "column conversion shell",
        );

        assert_eq!(
            driver.clicks(),
            vec![(CLICK_X, CLICK_Y), (CLICK_X, CLICK_Y)]
        );
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn assert_column_conversion_menu_contract_reports_mismatch() {
        let rows = valid_column_conversion_rows();
        let plan = must_ok(column_conversion_menu_plan(&rows), "column conversion plan");
        let diagnostic_script = must_ok(
            column_conversion_menu_diagnostic_script(&plan),
            "diagnostic script",
        );
        let driver = crate::drivers::mock::MockDriver::new()
            .with_script_result(&diagnostic_script, DIAGNOSTIC_JSON)
            .with_js_result(format!(r#"{{"x":{CLICK_X},"y":{CLICK_Y}}}"#).as_str())
            .with_js_result("true")
            .with_js_result("false");
        let harness = mock_harness(driver).await;

        let error = assert_column_conversion_menu_contract(&harness, &rows, SHORT_TIMEOUT)
            .await
            .expect_err("menu mismatch must fail closed");

        assert!(error.to_string().contains(COLUMN_CONVERSION_MENU_MISMATCH));
        assert!(
            error
                .to_string()
                .contains("preview:integer-to-text-valid-preview")
        );
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn wait_for_sample_data_succeeds_when_fixture_text_is_visible() {
        let driver = crate::drivers::mock::MockDriver::new().with_text(SAMPLE_ROW_COUNT_TEXT);
        let harness = mock_harness(driver).await;

        must_ok(
            wait_for_sample_data_with_timeout(&harness, SHORT_TIMEOUT).await,
            "sample data visible",
        );
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn wait_for_sample_data_times_out_when_fixture_text_is_absent() {
        let driver = crate::drivers::mock::MockDriver::new().with_text("empty table");
        let harness = mock_harness(driver).await;

        let error = wait_for_sample_data_with_timeout(&harness, SHORT_TIMEOUT)
            .await
            .expect_err("missing sample data must time out");

        assert!(matches!(error, crate::harness::HarnessError::Timeout(_)));
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn click_enabled_test_id_clicks_enabled_control() {
        let driver = crate::drivers::mock::MockDriver::new()
            .with_js_result(r#"{"found":true,"value":null}"#)
            .with_js_result(format!(r#"{{"x":{CLICK_X},"y":{CLICK_Y}}}"#).as_str());
        let harness = mock_harness(driver.clone()).await;

        must_ok(
            click_enabled_test_id(&harness, APPLY_BUTTON_ID).await,
            "enabled click",
        );

        assert_eq!(driver.clicks(), vec![(CLICK_X, CLICK_Y)]);
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn click_enabled_test_id_rejects_missing_control() {
        let driver = crate::drivers::mock::MockDriver::new().with_js_result(r#"{"found":false}"#);
        let harness = mock_harness(driver).await;

        let error = click_enabled_test_id(&harness, APPLY_BUTTON_ID)
            .await
            .expect_err("missing control must fail");

        assert!(matches!(error, crate::harness::HarnessError::ElementNotFound { .. }));
        must_ok(harness.teardown().await, "teardown");
    }
