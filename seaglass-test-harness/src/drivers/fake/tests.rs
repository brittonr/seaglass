    use super::*;

    #[tokio::test]
    async fn create_tab_increments_id() {
        let driver = MockDriver::new();
        let t1 = driver.create_tab("http://example.com").await.unwrap();
        let t2 = driver.create_tab("http://example.com").await.unwrap();
        assert_eq!(t1.0, "mock-1");
        assert_eq!(t2.0, "mock-2");
    }

    #[tokio::test]
    async fn text_returns_configured_value() {
        let driver = MockDriver::new().with_text("hello world");
        let tab = crate::driver::TabId("t".into());
        assert_eq!(driver.text(&tab, None).await.unwrap(), "hello world");
    }

    #[tokio::test]
    async fn exec_js_returns_fifo() {
        let driver = MockDriver::new()
            .with_js_result("first")
            .with_js_result("second");
        let tab = crate::driver::TabId("t".into());
        assert_eq!(driver.exec_js(&tab, "").await.unwrap(), "first");
        assert_eq!(driver.exec_js(&tab, "").await.unwrap(), "second");
        assert_eq!(driver.exec_js(&tab, "").await.unwrap(), ""); // empty when exhausted
    }

    #[tokio::test]
    async fn click_records_coords() {
        let driver = MockDriver::new();
        let tab = crate::driver::TabId("t".into());
        driver.click(&tab, 10, 20).await.unwrap();
        driver.click(&tab, 30, 40).await.unwrap();
        assert_eq!(driver.clicks(), vec![(10, 20), (30, 40)]);
    }

    #[tokio::test]
    async fn with_error_fails_all_ops() {
        let driver = MockDriver::new().with_error("boom");
        let result = driver.create_tab("x").await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("boom"));
    }

    #[tokio::test]
    async fn close_tab_records_and_succeeds() {
        let driver = MockDriver::new();
        let tab = crate::driver::TabId("tab-1".into());
        driver.close_tab(&tab).await.unwrap();
        driver.close_tab(&tab).await.unwrap(); // idempotent
        assert_eq!(driver.tabs_closed(), vec!["tab-1", "tab-1"]);
    }

    #[tokio::test]
    async fn text_uses_selector_map_when_available() {
        let driver = MockDriver::new()
            .with_text("full page text")
            .with_selector_text(".data-table", "table-only text");
        let tab = crate::driver::TabId("t".into());

        // With matching selector: returns selector-specific text
        assert_eq!(
            driver.text(&tab, Some(".data-table")).await.unwrap(),
            "table-only text"
        );
        // With unmatched selector: falls back to page_text
        assert_eq!(
            driver.text(&tab, Some(".other")).await.unwrap(),
            "full page text"
        );
        // With no selector: returns page_text
        assert_eq!(driver.text(&tab, None).await.unwrap(), "full page text");
    }

    #[tokio::test]
    async fn mouse_down_records_coords() {
        let driver = MockDriver::new();
        let tab = crate::driver::TabId("t".into());
        driver.mouse_down(&tab, 10, 20).await.unwrap();
        driver.mouse_down(&tab, 30, 40).await.unwrap();
        assert_eq!(driver.mouse_downs(), vec![(10, 20), (30, 40)]);
    }

    #[tokio::test]
    async fn mouse_move_records_coords() {
        let driver = MockDriver::new();
        let tab = crate::driver::TabId("t".into());
        driver.mouse_move(&tab, 50, 60).await.unwrap();
        assert_eq!(driver.mouse_moves(), vec![(50, 60)]);
    }

    #[tokio::test]
    async fn mouse_up_records_coords() {
        let driver = MockDriver::new();
        let tab = crate::driver::TabId("t".into());
        driver.mouse_up(&tab, 70, 80).await.unwrap();
        assert_eq!(driver.mouse_ups(), vec![(70, 80)]);
    }

    #[tokio::test]
    async fn console_logs_drains_buffer() {

        let driver = MockDriver::new().with_console_logs(vec![
            crate::driver::ConsoleEntry {
                level: crate::driver::ConsoleLevel::Log,
                text: "hello".into(),
            },
            crate::driver::ConsoleEntry {
                level: crate::driver::ConsoleLevel::Error,
                text: "boom".into(),
            },
        ]);
        let tab = crate::driver::TabId("t".into());

        let logs = driver.console_logs(&tab).await.unwrap();
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].text, "hello");
        assert_eq!(logs[1].level, crate::driver::ConsoleLevel::Error);

        // Second call returns empty (drained)
        let logs2 = driver.console_logs(&tab).await.unwrap();
        assert!(logs2.is_empty());
    }

    #[tokio::test]
    async fn exec_js_uses_script_map_when_available() {
        let driver = MockDriver::new()
            .with_js_result("fifo-result")
            .with_script_result("return 42", "42");
        let tab = crate::driver::TabId("t".into());

        // Matching script: returns mapped result (does not consume FIFO)
        assert_eq!(driver.exec_js(&tab, "return 42").await.unwrap(), "42");
        // Non-matching script: pops from FIFO queue
        assert_eq!(driver.exec_js(&tab, "other").await.unwrap(), "fifo-result");
        // FIFO exhausted: returns empty string
        assert_eq!(driver.exec_js(&tab, "other").await.unwrap(), "");
        // Mapped script still works after FIFO is empty
        assert_eq!(driver.exec_js(&tab, "return 42").await.unwrap(), "42");
    }
