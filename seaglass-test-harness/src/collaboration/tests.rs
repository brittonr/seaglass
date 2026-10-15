    use super::*;

    const TEST_TAB_ID: &str = "mock-tab";
    const WAIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

    #[tokio::test]
    async fn shared_data_table_normalization_waits_after_click() {
        let driver = crate::drivers::mock::MockDriver::new()
            .with_js_result(crate::dom_queries::DATA_TABLE_VIEW_ACTIVATION_CLICKED)
            .with_js_result("true");
        let tab = crate::driver::TabId(TEST_TAB_ID.to_owned());

        normalize_shared_data_table_view(&driver, &tab, WAIT_TIMEOUT)
            .await
            .expect("clicked shared-session normalization should pass");

        let scripts = driver.executed_scripts();
        assert_eq!(scripts.len(), 2);
        assert!(scripts[0].contains(crate::dom_queries::DATA_TABLE_TAB_TEST_ID));
        assert!(scripts[1].contains(crate::dom_queries::DATA_TABLE_VISIBLE_TEST_ID));
    }

    #[tokio::test]
    async fn shared_data_table_normalization_tolerates_missing_tab() {
        let driver =
            crate::drivers::mock::MockDriver::new().with_js_result(crate::dom_queries::DATA_TABLE_VIEW_ACTIVATION_MISSING);
        let tab = crate::driver::TabId(TEST_TAB_ID.to_owned());

        normalize_shared_data_table_view(&driver, &tab, WAIT_TIMEOUT)
            .await
            .expect("missing data table tab should not fail shared-session setup");

        assert_eq!(driver.executed_scripts().len(), 1);
    }
