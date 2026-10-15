//! `BrowserDriver` trait — the port through which all E2E tests interact with a browser.
//!
//! No test code touches browser automation APIs directly. Only adapters implement this trait.

/// Opaque identifier for a browser tab.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TabId(pub String);

/// Severity level for a browser console message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsoleLevel {
    Log,
    Warn,
    Error,
}

/// A single browser console message.
#[derive(Debug, Clone)]
pub struct ConsoleEntry {
    pub level: ConsoleLevel,
    pub text: String,
}

/// Errors returned by driver operations.
#[derive(Debug, thiserror::Error)]
pub enum DriverError {
    /// HTTP request to the driver backend failed.
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    /// The requested tab does not exist.
    #[error("Tab not found: {0}")]
    TabNotFound(String),

    /// JavaScript execution failed in the page context.
    #[error("JavaScript execution failed: {0}")]
    JsError(String),

    /// Operation exceeded the allowed time.
    #[error("Timeout after {0:?}")]
    Timeout(std::time::Duration),

    /// Catch-all for driver-specific errors.
    #[error("Driver error: {0}")]
    Other(String),
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fat_trait,
        reason = "the public browser port preserves compatibility across adapters while optional capability defaults fail closed under adapter tests"
    )
)]
/// Port: browser automation operations.
///
/// Object-safe, `Send + Sync`, fully async. Adapters implement this trait
/// to bridge to a concrete browser automation tool (the OMP Eval browser, for example).
#[async_trait::async_trait]
pub trait BrowserDriver: Send + Sync {
    /// Create a new tab navigated to `url`. Returns the tab identifier.
    async fn create_tab(&self, url: &str) -> Result<TabId, DriverError>;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "only the OMP browser adapter waits for asynchronous WASM test hooks; fake adapters model readiness directly"
        )
    )]
    /// Whether a visible dock must also wait for the asynchronously installed
    /// WASM E2E state hook before the app is ready.
    fn requires_app_state_hook(&self) -> bool {
        false
    }

    /// Navigate an existing tab to a new URL.
    async fn navigate(&self, tab: &TabId, url: &str) -> Result<(), DriverError>;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
        )
    )]
    /// Click at pixel coordinates within the tab viewport.
    async fn click(&self, tab: &TabId, x: u32, y: u32) -> Result<(), DriverError>;

    /// Type text into the currently focused element.
    async fn type_text(&self, tab: &TabId, text: &str) -> Result<(), DriverError>;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
        )
    )]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "optional browser capabilities fail closed by default so adapters can preserve compatibility without claiming unsupported effects"
        )
    )]
    /// Fill an input identified by `data-testid` using a driver-native fast path.
    ///
    /// Returns `Ok(true)` when the adapter completed the fill. Returns `Ok(false)`
    /// when the adapter does not support this operation or the target was not found,
    /// allowing the harness to fall back to click + select-all + type.
    async fn fill_text_by_test_id(
        &self,
        _tab: &TabId,
        _test_id: &str,
        _text: &str,
    ) -> Result<bool, DriverError> {
        Ok(false)
    }

    /// Press a key or key combination (e.g. "Enter", "Escape", "ctrl+a").
    async fn press_key(&self, tab: &TabId, key: &str) -> Result<(), DriverError>;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
        )
    )]
    /// Scroll at the given coordinates. Positive `delta_y` scrolls down.
    async fn scroll(&self, tab: &TabId, x: u32, y: u32, delta_y: i32) -> Result<(), DriverError>;

    /// Capture the tab viewport as a PNG image.
    async fn screenshot(&self, tab: &TabId) -> Result<Vec<u8>, DriverError>;

    /// Extract visible text from the page. If `selector` is provided, scope
    /// extraction to matching elements.
    async fn text(&self, tab: &TabId, selector: Option<&str>) -> Result<String, DriverError>;

    /// Execute JavaScript in the page context and return the result as a string.
    async fn exec_js(&self, tab: &TabId, script: &str) -> Result<String, DriverError>;

    /// Close a tab. Idempotent — closing an already-closed tab is not an error.
    async fn close_tab(&self, tab: &TabId) -> Result<(), DriverError>;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
        )
    )]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "optional browser capabilities fail closed by default so adapters can preserve compatibility without claiming unsupported effects"
        )
    )]
    /// Press a mouse button at coordinates without releasing.
    async fn mouse_down(&self, _tab: &TabId, _x: u32, _y: u32) -> Result<(), DriverError> {
        Err(DriverError::Other("mouse_down not implemented".into()))
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
        )
    )]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "optional browser capabilities fail closed by default so adapters can preserve compatibility without claiming unsupported effects"
        )
    )]
    /// Move the mouse to coordinates (while a button may be held).
    async fn mouse_move(&self, _tab: &TabId, _x: u32, _y: u32) -> Result<(), DriverError> {
        Err(DriverError::Other("mouse_move not implemented".into()))
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
        )
    )]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "optional browser capabilities fail closed by default so adapters can preserve compatibility without claiming unsupported effects"
        )
    )]
    /// Release the mouse button at coordinates.
    async fn mouse_up(&self, _tab: &TabId, _x: u32, _y: u32) -> Result<(), DriverError> {
        Err(DriverError::Other("mouse_up not implemented".into()))
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "optional browser capabilities fail closed by default so adapters can preserve compatibility without claiming unsupported effects"
        )
    )]
    /// Return recent browser console messages (log, warn, error).
    /// Returns an empty vec if the driver doesn't support console capture.
    async fn console_logs(&self, _tab: &TabId) -> Result<Vec<ConsoleEntry>, DriverError> {
        Ok(Vec::new())
    }
}

/// Compile-time check: the trait is object-safe.
fn _assert_object_safe(_: &dyn BrowserDriver) {}
