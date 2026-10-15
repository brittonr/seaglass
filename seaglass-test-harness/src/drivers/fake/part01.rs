#[cfg(test)]
use crate::interface::BrowserDriver;




/// Internal state for the mock driver.
#[derive(Default)]
struct MockState {
    page_text: String,
    js_results: std::collections::VecDeque<String>,
    screenshot_png: Vec<u8>,
    recorded_clicks: Vec<(u32, u32)>,
    recorded_keys: Vec<String>,
    recorded_typed: Vec<String>,
    recorded_fast_fills: Vec<(String, String)>,
    recorded_scrolls: Vec<(u32, u32, i32)>,
    recorded_navigations: Vec<String>,
    recorded_created_urls: Vec<String>,
    recorded_scripts: Vec<String>,
    fast_fill_supported: bool,
    recorded_mouse_downs: Vec<(u32, u32)>,
    recorded_mouse_moves: Vec<(u32, u32)>,
    recorded_mouse_ups: Vec<(u32, u32)>,
    console_logs: std::collections::VecDeque<crate::driver::ConsoleEntry>,
    tabs_created: u32,
    tabs_closed: Vec<String>,
    should_fail: Option<String>,
    /// Selector-specific text responses. Checked before `page_text`.
    selector_texts: std::collections::HashMap<String, String>,
    /// Script-specific results. Checked before the FIFO `js_results` queue.
    script_results: std::collections::HashMap<String, String>,
}

/// Mock `BrowserDriver` for testing harness logic.
///
/// Configure canned responses with builder methods, then inspect
/// recorded interactions after the test.
#[derive(Clone)]
pub struct MockDriver {
    state: std::sync::Arc<std::sync::Mutex<MockState>>,
}

impl MockDriver {
    /// Create a mock driver with empty defaults.
    pub fn new() -> Self {
        Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(MockState::default())),
        }
    }

    /// Set the text returned by `text()`.
    pub fn with_text(self, text: &str) -> Self {
        self.lock_state().page_text = text.to_owned();
        self
    }

    /// Enqueue a result for `exec_js()`. Results are returned in FIFO order.
    /// When the queue is empty, `exec_js` returns an empty string.
    pub fn with_js_result(self, result: &str) -> Self {
        self.lock_state().js_results.push_back(result.to_owned());
        self
    }

    /// Set the PNG bytes returned by `screenshot()`.
    pub fn with_screenshot(self, png_bytes: Vec<u8>) -> Self {
        self.lock_state().screenshot_png = png_bytes;
        self
    }

    /// Enable the driver-native fast fill path.
    pub fn with_fast_fill_support(self) -> Self {
        self.lock_state().fast_fill_supported = true;
        self
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Map a CSS selector to a specific text response.
    ///
    /// When `text(Some(selector))` is called, returns this text instead of
    /// the global `page_text`. Falls back to `page_text` for unmatched selectors.
    pub fn with_selector_text(self, selector: &str, text: &str) -> Self {
        self.lock_state()
            .selector_texts
            .insert(selector.to_owned(), text.to_owned());
        self
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Map a JS script (exact match) to a result.
    ///
    /// When `exec_js(script)` is called with this exact script, returns the
    /// mapped result instead of popping from the FIFO queue.
    pub fn with_script_result(self, script: &str, result: &str) -> Self {
        self.lock_state()
            .script_results
            .insert(script.to_owned(), result.to_owned());
        self
    }

    /// Set console log entries to return from `console_logs()`.
    /// Entries are drained on each call (FIFO).
    pub fn with_console_logs(self, entries: Vec<crate::driver::ConsoleEntry>) -> Self {
        self.lock_state().console_logs = std::collections::VecDeque::from(entries);
        self
    }

    /// Make all operations fail with the given message.
    pub fn with_error(self, msg: &str) -> Self {
        self.lock_state().should_fail = Some(msg.to_owned());
        self
    }

    /// Return all recorded click coordinates.
    pub fn clicks(&self) -> Vec<(u32, u32)> {
        self.lock_state().recorded_clicks.clone()
    }

    /// Return all recorded key presses.
    pub fn keys_pressed(&self) -> Vec<String> {
        self.lock_state().recorded_keys.clone()
    }

    /// Return all recorded typed text.
    pub fn text_typed(&self) -> Vec<String> {
        self.lock_state().recorded_typed.clone()
    }

    /// Return all recorded driver-native fast fills.
    pub fn fast_fills(&self) -> Vec<(String, String)> {
        self.lock_state().recorded_fast_fills.clone()
    }

    /// Return all recorded scroll requests.
    pub fn scrolls(&self) -> Vec<(u32, u32, i32)> {
        self.lock_state().recorded_scrolls.clone()
    }

    /// Return tab IDs that were closed.
    pub fn tabs_closed(&self) -> Vec<String> {
        self.lock_state().tabs_closed.clone()
    }

    /// Return all URLs passed to `navigate()`.
    pub fn navigations(&self) -> Vec<String> {
        self.lock_state().recorded_navigations.clone()
    }

    /// Return all URLs passed to `create_tab()`.
    pub fn created_tab_urls(&self) -> Vec<String> {
        self.lock_state().recorded_created_urls.clone()
    }

    /// Return all JavaScript snippets passed to `exec_js()`.
    pub fn executed_scripts(&self) -> Vec<String> {
        self.lock_state().recorded_scripts.clone()
    }

    /// Return all recorded mouse_down coordinates.
    pub fn mouse_downs(&self) -> Vec<(u32, u32)> {
        self.lock_state().recorded_mouse_downs.clone()
    }

    /// Return all recorded mouse_move coordinates.
    pub fn mouse_moves(&self) -> Vec<(u32, u32)> {
        self.lock_state().recorded_mouse_moves.clone()
    }

    /// Return all recorded mouse_up coordinates.
    pub fn mouse_ups(&self) -> Vec<(u32, u32)> {
        self.lock_state().recorded_mouse_ups.clone()
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
    /// Lock state, recovering from poisoned mutexes during test cleanup.
    fn lock_state(&self) -> std::sync::MutexGuard<'_, MockState> {
        match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Check if an error is configured, return it if so.
    fn check_error(state: &MockState) -> Result<(), crate::driver::DriverError> {
        if let Some(msg) = &state.should_fail {
            Err(crate::driver::DriverError::Other(msg.clone()))
        } else {
            Ok(())
        }
    }
}

impl Default for MockDriver {
    fn default() -> Self {
        Self::new()
    }
}
