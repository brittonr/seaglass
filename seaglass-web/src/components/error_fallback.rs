//! Error fallback component for ErrorBoundary wrappers.
//!
//! Renders a styled error message when a panel component fails.
//! Pure RSX — no platform imports.

use dioxus::prelude::*;

/// Renders a terminal-themed error message when a component panics or returns an error.
///
/// Used as the fallback for `ErrorBoundary` wrappers around major panels.
#[component]
pub fn ErrorFallback(panel_name: String) -> Element {
    rsx! {
        div {
            "data-testid": "error-fallback",
            style: "
                display: flex;
                flex-direction: column;
                align-items: center;
                justify-content: center;
                padding: var(--space-xl);
                font-family: var(--font-mono);
                color: var(--color-text-muted);
                border: 1px solid var(--color-border-secondary);
                background: var(--color-bg-secondary);
                height: 100%;
                min-height: 120px;
            ",

            span {
                style: "font-size: var(--font-size-2xl); margin-bottom: var(--space-sm);",
                "⚠"
            }
            span {
                style: "
                    font-size: var(--font-size-sm);
                    text-transform: uppercase;
                    letter-spacing: 0.05em;
                    font-weight: 600;
                ",
                "Something went wrong in {panel_name}."
            }
        }
    }
}
