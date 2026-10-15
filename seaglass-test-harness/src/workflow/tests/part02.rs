#[tokio::test]
    async fn click_enabled_test_id_rejects_disabled_control() {
        let driver = crate::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"value":""}"#);
        let harness = mock_harness(driver).await;

        let error = click_enabled_test_id(&harness, APPLY_BUTTON_ID)
            .await
            .expect_err("disabled control must fail");

        assert!(error.to_string().contains(DISABLED_CONTROL_ERROR));
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn wait_and_click_by_test_id_clicks_visible_control() {
        let driver = crate::drivers::mock::MockDriver::new()
            .with_js_result(format!(r#"{{"x":{CLICK_X},"y":{CLICK_Y}}}"#).as_str());
        let harness = mock_harness(driver.clone()).await;

        must_ok(
            harness
                .wait_and_click_by_test_id(APPLY_BUTTON_ID, SHORT_TIMEOUT)
                .await,
            "wait and click visible control",
        );

        assert_eq!(driver.clicks(), vec![(CLICK_X, CLICK_Y)]);
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn wait_and_click_by_test_id_times_out_when_control_missing() {
        let driver = crate::drivers::mock::MockDriver::new().with_js_result("null");
        let harness = mock_harness(driver.clone()).await;

        let error = harness
            .wait_and_click_by_test_id(MISSING_BUTTON_ID, SHORT_TIMEOUT)
            .await
            .expect_err("missing control must time out");

        assert!(matches!(error, crate::harness::HarnessError::ElementNotFound { .. }));
        assert!(driver.clicks().is_empty());
        must_ok(harness.teardown().await, "teardown");
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
    #[tokio::test]
    async fn click_menu_item_reuses_wait_result_for_item_click() {
        let driver = crate::drivers::mock::MockDriver::new()
            .with_js_result(format!(r#"{{"x":{CLICK_X},"y":{CLICK_Y}}}"#).as_str())
            .with_js_result(
                format!(r#"{{"x":{MENU_ITEM_CLICK_X},"y":{MENU_ITEM_CLICK_Y}}}"#).as_str(),
            );
        let harness = mock_harness(driver.clone()).await;

        must_ok(
            click_menu_item(
                &harness,
                MenuItemTarget {
                    menu_test_id: "edit-menu",
                    item_test_id: "edit-menu-undo",
                },
            )
            .await,
            "click menu item",
        );

        assert_eq!(
            driver.clicks(),
            vec![(CLICK_X, CLICK_Y), (MENU_ITEM_CLICK_X, MENU_ITEM_CLICK_Y)]
        );
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn select_searchable_exact_uses_fast_dispatch_when_available() {
        let driver = crate::drivers::mock::MockDriver::new()
            .with_js_result(FAST_SEARCHABLE_TYPED_RESULT)
            .with_js_result(FAST_SEARCHABLE_SELECTED_RESULT);
        let harness = mock_harness(driver.clone()).await;

        must_ok(
            select_searchable_exact(
                &harness,
                SearchableSelectTarget {
                    test_id: "transform-type-select",
                    value: "UpperCase",
                },
            )
            .await,
            "fast searchable select",
        );

        assert!(driver.clicks().is_empty());
        assert!(driver.keys_pressed().is_empty());
        assert!(driver.text_typed().is_empty());
        assert_eq!(
            driver.executed_scripts().len(),
            EXPECTED_FAST_SEARCHABLE_SCRIPT_COUNT
        );
        must_ok(harness.teardown().await, "teardown");
    }

    #[tokio::test]
    async fn select_searchable_exact_falls_back_to_native_clicks_when_fast_dispatch_misses() {
        let driver = crate::drivers::mock::MockDriver::new()
            .with_js_result("missing-input")
            .with_js_result(format!(r#"{{"x":{CLICK_X},"y":{CLICK_Y}}}"#).as_str())
            .with_js_result("")
            .with_js_result("true")
            .with_js_result(
                format!(r#"{{"x":{MENU_ITEM_CLICK_X},"y":{MENU_ITEM_CLICK_Y}}}"#).as_str(),
            );
        let harness = mock_harness(driver.clone()).await;

        must_ok(
            select_searchable_exact(
                &harness,
                SearchableSelectTarget {
                    test_id: "transform-column-select",
                    value: "name",
                },
            )
            .await,
            "fallback searchable select",
        );

        assert_eq!(
            driver.clicks(),
            vec![(CLICK_X, CLICK_Y), (MENU_ITEM_CLICK_X, MENU_ITEM_CLICK_Y)]
        );
        assert_eq!(driver.text_typed(), vec!["name".to_owned()]);
        assert!(driver.keys_pressed().is_empty());
        must_ok(harness.teardown().await, "teardown");
    }
