//! Imperative shell: clipboard operations.
//!
//! Encapsulates browser clipboard API access behind a platform-agnostic interface.

use super::browser_platform::ClipboardTextWriter;

const CLIPBOARD_SHELL_OWNER: &str = "browser clipboard shell";

/// Domain facts needed before a clipboard shell effect is requested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipboardCopyFacts<'a> {
    pub content: &'a str,
}

/// Port request consumed by the clipboard shell adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipboardCopyRequest<'a> {
    pub content: &'a str,
    pub shell_owner: &'static str,
}

/// Explicit clipboard shell dispatch failures.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ClipboardCopyError {
    #[error("clipboard shell dispatch failed in {shell_owner}: {reason}")]
    Dispatch {
        shell_owner: &'static str,
        reason: String,
    },
}

/// Prepare a clipboard shell request without touching browser APIs.
///
/// Functional core: deterministic for the supplied facts.
pub fn prepare_clipboard_copy_request(facts: ClipboardCopyFacts<'_>) -> ClipboardCopyRequest<'_> {
    ClipboardCopyRequest {
        content: facts.content,
        shell_owner: CLIPBOARD_SHELL_OWNER,
    }
}

/// Dispatch a prepared clipboard request through the supplied shell port.
pub fn dispatch_clipboard_copy(
    request: ClipboardCopyRequest<'_>,
    clipboard: &impl ClipboardTextWriter,
) -> Result<(), ClipboardCopyError> {
    clipboard
        .dispatch_write_text(request.content)
        .map_err(|error| ClipboardCopyError::Dispatch {
            shell_owner: request.shell_owner,
            reason: error.to_string(),
        })
}

fn copy_to_clipboard_with_port(content: &str, clipboard: &impl ClipboardTextWriter) -> bool {
    let request = prepare_clipboard_copy_request(ClipboardCopyFacts { content });
    match dispatch_clipboard_copy(request, clipboard) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!("{}", error);
            false
        }
    }
}

/// Copy text content to the system clipboard.
///
/// Returns `true` when the copy request was dispatched successfully.
/// Browser-side failures are surfaced through tracing warnings.
pub fn copy_to_clipboard(content: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let clipboard = super::browser_platform::BrowserClipboard;
        copy_to_clipboard_with_port(content, &clipboard)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let clipboard = super::browser_platform::UnavailableClipboard;
        copy_to_clipboard_with_port(content, &clipboard)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        copy_to_clipboard, dispatch_clipboard_copy, prepare_clipboard_copy_request,
        ClipboardCopyError, ClipboardCopyFacts, ClipboardTextWriter,
    };
    use seaglass_platform::PlatformError;
    use std::cell::RefCell;

    const COPIED_TEXT: &str = "copied text";
    const CLIPBOARD_MISSING_REASON: &str = "clipboard missing";

    #[test]
    fn prepare_clipboard_copy_request_names_shell_owner() {
        let request = prepare_clipboard_copy_request(ClipboardCopyFacts {
            content: COPIED_TEXT,
        });

        assert_eq!(request.content, COPIED_TEXT);
        assert_eq!(request.shell_owner, super::CLIPBOARD_SHELL_OWNER);
    }

    #[test]
    fn dispatch_clipboard_copy_uses_supplied_port() {
        let clipboard = RecordingClipboard::default();
        let request = prepare_clipboard_copy_request(ClipboardCopyFacts {
            content: COPIED_TEXT,
        });

        dispatch_clipboard_copy(request, &clipboard).expect("copy dispatch should succeed");

        assert_eq!(
            clipboard.last_content.borrow().as_deref(),
            Some(COPIED_TEXT)
        );
    }

    #[test]
    fn dispatch_clipboard_copy_surfaces_shell_failure() {
        let request = prepare_clipboard_copy_request(ClipboardCopyFacts {
            content: COPIED_TEXT,
        });

        let error = dispatch_clipboard_copy(request, &FailingClipboard)
            .expect_err("failing clipboard port should surface an error");

        assert!(matches!(
            error,
            ClipboardCopyError::Dispatch { shell_owner, reason }
                if shell_owner == super::CLIPBOARD_SHELL_OWNER
                    && reason.contains(CLIPBOARD_MISSING_REASON)
        ));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_clipboard_copy_degrades_explicitly() {
        assert!(!copy_to_clipboard(COPIED_TEXT));
    }

    #[derive(Default)]
    struct RecordingClipboard {
        last_content: RefCell<Option<String>>,
    }

    impl ClipboardTextWriter for RecordingClipboard {
        fn dispatch_write_text(&self, content: &str) -> Result<(), PlatformError> {
            self.last_content.borrow_mut().replace(content.to_string());
            Ok(())
        }
    }

    struct FailingClipboard;

    impl ClipboardTextWriter for FailingClipboard {
        fn dispatch_write_text(&self, _content: &str) -> Result<(), PlatformError> {
            Err(PlatformError::WebApi(CLIPBOARD_MISSING_REASON.to_string()))
        }
    }
}
