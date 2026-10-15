#![allow(clippy::module_name_repetitions)]
//! Imperative shell: application entry point and initialization.

// src/main.rs
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(non_snake_case)]

///////////////////////////////////////////////
// ============== Imports ====================
///////////////////////////////////////////////
// r[impl web-entrypoint.library-owned-module-tree]
// r[verify web-entrypoint.library-owned-module-tree.scenario.strict-gate]
use seaglass_web::{commands, components, hooks, models, services, theme};

// Model imports
use models::DataChannel;
use seaglass_types::pipeline::Pipeline;

#[cfg(target_arch = "wasm32")]
use dioxus_sdk::storage::{LocalStorage, StorageBacking};
// Hook imports
use crate::hooks::use_pipeline_radios_mut;

// Service imports
use services::app_controller::AppController;
use services::keyboard::manager::{Controller, GlobalShortcutArgs};
use services::keyboard_service::KeyboardServiceProvider;

// Theme imports
use theme::{ThemeChannel, ThemeState};

// Utility imports

// Component imports
use components::advanced_validation::panel::AdvancedValidationPanel;
use components::agent_panel::AgentPanel;

use components::error_panel::ErrorPanel;
use components::layout::LayoutCustomizationPanel;

// External crate imports
use dioxus::prelude::*;
use dioxus_document as document;
use dioxus_radio::prelude::*;
// Storage backing not currently used - LocalStorage handled via platform module
// use dioxus_sdk::storage::StorageBacking;

// Static CSS assets - must be defined as statics to use with document::Stylesheet
static CSS_UTILITIES: Asset = asset!("/assets/utilities.css");
static CSS_COMPONENTS: Asset = asset!("/assets/component-styles.css");
static CSS_DIOXUS_BRIDGE: Asset = asset!("/assets/dioxus-bridge.css");
static CSS_MENU_BAR: Asset = asset!("/assets/menu-bar.css");
static CSS_COMMAND_PALETTE: Asset = asset!("/assets/command-palette.css");
static CSS_TERMINAL_THEME: Asset = asset!("/assets/terminal-theme.css");
static CSS_PIPELINE_CANVAS: Asset = asset!("/assets/pipeline-canvas.css");
static CSS_VISUAL_MAPPING_EDITOR: Asset = asset!("/assets/visual-mapping-editor.css");

// Primitive component CSS assets
static CSS_TERMINAL_BUTTON: Asset = asset!("/assets/primitives/terminal_button.css");
static CSS_TERMINAL_INPUT: Asset = asset!("/assets/primitives/terminal_input.css");
static CSS_TERMINAL_SELECT: Asset = asset!("/assets/primitives/terminal_select.css");
static CSS_TERMINAL_TEXTAREA: Asset = asset!("/assets/primitives/terminal_textarea.css");
static CSS_CHECKBOX: Asset = asset!("/assets/primitives/checkbox.css");
static CSS_DIALOG: Asset = asset!("/assets/primitives/dialog.css");
static CSS_SELECT: Asset = asset!("/assets/primitives/select.css");

///////////////////////////////////////////////
// =========== Helper Functions ==============
///////////////////////////////////////////////

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const MAX_BROWSER_ERROR_DETAIL_CHARS: usize = 240;
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const REDACTED_BROWSER_DETAIL: &str = "[redacted]";
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const REDACTED_BROWSER_URL: &str = "[redacted-url]";

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn redact_browser_error_detail(detail: &str) -> String {
    let token_count = detail.split_whitespace().count();
    let mut redacted = Vec::with_capacity(token_count);
    for token in detail.split_whitespace() {
        redacted.push(redact_browser_error_token(token));
    }

    bound_browser_error_detail(&redacted.join(" "))
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn redact_browser_error_token(token: &str) -> String {
    if token.starts_with("http://") || token.starts_with("https://") || token.starts_with("file://")
    {
        return REDACTED_BROWSER_URL.to_string();
    }

    for key in ["token=", "secret=", "password=", "email="] {
        if let Some((prefix, _)) = token.split_once(key) {
            return format!("{prefix}{key}{REDACTED_BROWSER_DETAIL}");
        }
    }

    if token.contains('/') || token.contains('\\') {
        return REDACTED_BROWSER_DETAIL.to_string();
    }

    token.to_string()
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn bound_browser_error_detail(detail: &str) -> String {
    let mut bounded = String::new();
    for ch in detail.chars().take(MAX_BROWSER_ERROR_DETAIL_CHARS) {
        bounded.push(ch);
    }
    bounded
}

///////////////////////////////////////////////
// =========== Top-Level Components ==========
///////////////////////////////////////////////

/// Main entry point for the Dioxus application
///
/// # Error visibility
///
/// Dioxus 0.7 provides three layers of error forwarding to `dx serve`:
///
/// 1. **Panic hook** — `dioxus-web` devtools sets `std::panic::set_hook()` inside
///    `dioxus::launch()`. Panics are logged via `console.error` with a JS stack
///    trace and shown as a toast in the browser.
///
/// 2. **Console monkey-patch** — `patch_console.ts` intercepts
///    `console.log/info/warn/error/debug` and forwards them over WebSocket to
///    the `dx serve` terminal.
///
/// 3. **tracing-wasm** — `dioxus::logger::initialize_default()` routes
///    `tracing::*` macros → `console.*` → monkey-patch → dx serve.
///
/// We add window-level `error` and `unhandledrejection` listeners to catch
/// JS-side errors that bypass both the panic hook and tracing. These feed
/// into `tracing::error!` which flows through the same pipeline above.
// r[verify web-entrypoint.library-owned-module-tree.scenario.wasm-compatibility]
fn main() {
    // Initialize Dioxus logger (tracing → browser console via tracing-wasm).
    // In debug builds: DEBUG level. In release: INFO level.
    dioxus::logger::initialize_default();

    // Install window-level error handlers to catch uncaught JS errors and
    // promise rejections that bypass Rust's panic hook and tracing.
    #[cfg(target_arch = "wasm32")]
    install_global_error_handlers();
    #[cfg(all(target_arch = "wasm32", debug_assertions))]
    services::app_idle_service::install_app_idle_test_hook();

    tracing::info!("🚀 Seaglass starting - logger initialized");
    tracing::debug!("Debug logging enabled");

    // Initialize the shell-owned debug adapter.
    #[cfg(feature = "debug")]
    seaglass_platform::diagnostics::initialize_debug_system(0);

    // Initialize application (without duplicate logger init)
    AppController::initialize();

    // Launch the main application.
    // dioxus-web devtools (default feature) sets up:
    //   - panic hook with console.error + toast
    //   - console.* monkey-patch → WebSocket → dx serve
    dioxus::launch(app);
}

/// Install window-level error and unhandled rejection listeners.
///
/// Dioxus devtools already handle panics (via panic hook) and tracing output
/// (via console monkey-patch). These listeners catch the remaining gap:
/// uncaught JS errors and failed promise rejections from WASM glue code,
/// which fire as window events but don't go through `console.error`.
///
/// The handlers route through `tracing::error!` → tracing-wasm →
/// `console.error()` → monkey-patch → WebSocket → dx serve terminal.
#[cfg(target_arch = "wasm32")]
fn install_global_error_handlers() {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };

    // "error" event — catches uncaught synchronous JS errors
    let onerror = Closure::<dyn Fn(web_sys::ErrorEvent)>::new(move |event: web_sys::ErrorEvent| {
        tracing::error!(
            "Uncaught browser error: message={} source={} line={} column={}",
            redact_browser_error_detail(&event.message()),
            redact_browser_error_detail(&event.filename()),
            event.lineno(),
            event.colno()
        );
    });
    let _ = window.add_event_listener_with_callback("error", onerror.as_ref().unchecked_ref());
    onerror.forget(); // leak intentionally — lives for the page lifetime

    // "unhandledrejection" event — catches failed promise rejections
    let onrejection = Closure::<dyn Fn(web_sys::PromiseRejectionEvent)>::new(
        move |event: web_sys::PromiseRejectionEvent| {
            let reason = format!("{:?}", event.reason());
            tracing::error!(
                "Unhandled promise rejection: reason={}",
                redact_browser_error_detail(&reason)
            );
        },
    );
    let _ = window.add_event_listener_with_callback(
        "unhandledrejection",
        onrejection.as_ref().unchecked_ref(),
    );
    onrejection.forget(); // leak intentionally — lives for the page lifetime

    tracing::debug!("Global WASM error handlers installed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_error_redaction_removes_urls_paths_and_sensitive_values() {
        let detail = "failed https://example.test/path?token=secret /home/user/file.csv token=secret email=a@example.test";
        let redacted = redact_browser_error_detail(detail);

        assert!(!redacted.contains("example.test"));
        assert!(!redacted.contains("/home/user"));
        assert!(!redacted.contains("secret"));
        assert!(!redacted.contains("a@example.test"));
        assert!(redacted.contains(REDACTED_BROWSER_URL));
        assert!(redacted.contains(REDACTED_BROWSER_DETAIL));
    }

    #[test]
    fn browser_error_redaction_preserves_bounded_plain_diagnostics() {
        let redacted = redact_browser_error_detail("TypeError at line 4");

        assert_eq!(redacted, "TypeError at line 4");
    }

    #[test]
    fn browser_error_redaction_bounds_output() {
        let oversized_detail_bytes = MAX_BROWSER_ERROR_DETAIL_CHARS
            .checked_add(32)
            .expect("browser error redaction test size should fit usize");
        let detail = "x".repeat(oversized_detail_bytes);
        let redacted = redact_browser_error_detail(&detail);

        assert_eq!(redacted.chars().count(), MAX_BROWSER_ERROR_DETAIL_CHARS);
    }
}

/// Application state structure for the main app component
#[derive(Clone, Copy, PartialEq)]
struct ApplicationState {
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<crate::commands::history::CommandHistory, DataChannel>,
    theme_radio: Radio<ThemeState, ThemeChannel>,
}

/// Panel visibility state structure
#[derive(Clone, Copy, PartialEq)]
struct PanelVisibilityState {
    show_history_panel: Signal<bool>,
    show_advanced_validation_panel: Signal<bool>,
    show_error_panel: Signal<bool>,
    show_command_palette: Signal<bool>,
    show_layout_customization: Signal<bool>,
    show_agent_panel: Signal<bool>,
}

/// Toast notification state structure
#[derive(Clone, Copy, PartialEq)]
struct ToastState {
    toasts: Signal<Vec<seaglass_ui_model::notifications::Notification>>,
    toast_service: Signal<crate::components::toast::ToastService>,
}

/// Sets up application state including radio stations and persistence
fn setup_application_state() -> ApplicationState {
    // Initialize radio stations
    AppController::initialize_radio_stations();

    // Set up radio connections for state management
    let (global_radio, command_history_radio) = use_pipeline_radios_mut();
    let theme_radio = use_radio::<ThemeState, ThemeChannel>(ThemeChannel::Cycle);

    ApplicationState {
        global_radio,
        command_history_radio,
        theme_radio,
    }
}

/// Sets up panel visibility signals
fn setup_panel_visibility() -> PanelVisibilityState {
    PanelVisibilityState {
        show_history_panel: use_signal(|| false),
        show_advanced_validation_panel: use_signal(|| false),
        show_error_panel: use_signal(|| false),
        show_command_palette: use_signal(|| false),
        show_layout_customization: use_signal(|| false),
        show_agent_panel: use_signal(|| true),
    }
}

/// Sets up toast notification state
fn setup_toast_notifications() -> ToastState {
    ToastState {
        toasts: use_signal(|| Vec::<seaglass_ui_model::notifications::Notification>::new()),
        toast_service: use_signal(|| crate::components::toast::ToastService::new()),
    }
}

/// The root component of the Dioxus application
fn app() -> Element {
    // Test logging to verify it appears in both terminal and browser console
    tracing::info!("🚀 Seaglass application starting up!");
    tracing::debug!("Debug logging is enabled");

    // Populate Nickel evaluator with transformation metadata for typed param contracts.
    // OnceLock ensures this runs at most once even if app() re-renders.
    if let Ok(metadata) =
        services::transformation_registry_service::list_transformation_metadata_for_contracts()
    {
        seaglass_nickel::set_transformation_metadata(metadata);
    }

    // Initialize terminal theme from localStorage
    #[cfg(target_arch = "wasm32")]
    {
        tracing::debug!("Initializing theme from localStorage");

        let saved_theme = LocalStorage::get::<String>(&"terminal-theme".to_string())
            .unwrap_or("light".to_string());
        tracing::debug!("Retrieved theme from localStorage: '{}'", saved_theme);

        let root_theme = crate::services::browser_shell::root_data_theme_attr(&saved_theme);
        match root_theme {
            Some("dark-terminal") => tracing::debug!("Applying dark theme"),
            Some("retro-terminal") => tracing::debug!("Applying retro theme"),
            _ => tracing::debug!("Applying light theme (removing data-theme attribute)"),
        }

        crate::services::theme_service::set_root_data_theme(root_theme);

        // Verify the change took effect
        if let Some(window) = web_sys::window() {
            if let Some(document) = window.document() {
                if let Some(html) = document.document_element() {
                    match html.get_attribute("data-theme") {
                        Some(theme) => tracing::debug!("After init - data-theme: '{}'", theme),
                        None => tracing::debug!(
                            "After init - data-theme attribute is None (light theme)"
                        ),
                    }
                }
            }
        }

        tracing::info!("Loaded terminal theme: {}", saved_theme);
    }

    let app_state = setup_application_state();
    let panel_state = setup_panel_visibility();
    let toast_state = setup_toast_notifications();
    debug_assert!(!(panel_state.show_history_panel)());
    debug_assert!((toast_state.toasts)().is_empty());

    #[cfg(all(target_arch = "wasm32", debug_assertions))]
    {
        let reset_handles = services::e2e_state_reset_service::E2eStateResetHandles {
            global_radio: app_state.global_radio,
            command_history_radio: app_state.command_history_radio,
            show_history_panel: panel_state.show_history_panel,
            show_advanced_validation_panel: panel_state.show_advanced_validation_panel,
            show_error_panel: panel_state.show_error_panel,
            show_command_palette: panel_state.show_command_palette,
            show_layout_customization: panel_state.show_layout_customization,
            show_agent_panel: panel_state.show_agent_panel,
        };
        let app_state_handles = services::app_state_snapshot_service::E2eAppStateSnapshotHandles {
            global_radio: app_state.global_radio,
            show_command_palette: panel_state.show_command_palette,
        };
        let readiness_handles =
            services::app_readiness_snapshot_service::E2eAppReadinessSnapshotHandles {
                global_radio: app_state.global_radio,
            };
        use_hook(move || {
            services::e2e_state_reset_service::install_e2e_state_reset_hook(reset_handles);
            services::app_state_snapshot_service::install_app_state_snapshot_hook(
                app_state_handles,
            );
            services::app_readiness_snapshot_service::install_app_readiness_snapshot_hook(
                readiness_handles,
            );
        });
    }

    render_main_layout(app_state, panel_state, toast_state)
}

/// Renders the main application layout
fn render_main_layout(
    app_state: ApplicationState,
    panel_state: PanelVisibilityState,
    toast_state: ToastState,
) -> Element {
    render_application_ui(app_state, panel_state, toast_state)
}

/// Component that handles keyboard events for the application
#[component]
fn KeyboardHandler(
    children: Element,
    app_state: ApplicationState,
    panel_state: PanelVisibilityState,
    toast_state: ToastState,
) -> Element {
    // Install a document-level keydown listener so keyboard shortcuts work
    // even when focus isn't on a child of this div (fixes ABP E2E tests
    // and focus edge cases for real users).
    use_hook(|| {
        #[cfg(target_arch = "wasm32")]
        {
            use services::global_keyboard_listener::{
                install_document_keyboard_listener, GlobalShortcutHandles,
            };
            install_document_keyboard_listener(GlobalShortcutHandles {
                show_command_palette: panel_state.show_command_palette,
                show_history_panel: panel_state.show_history_panel,
                show_error_panel: panel_state.show_error_panel,
                show_layout_customization: panel_state.show_layout_customization,
                global_radio: app_state.global_radio,
                command_history_radio: app_state.command_history_radio,
            });
        }
    });

    rsx! {
        div {
            onkeydown: move |evt: KeyboardEvent| {
                let mut global_radio = app_state.global_radio;
                let mut command_history_radio = app_state.command_history_radio;
                let mut theme_radio = app_state.theme_radio;
                let toasts = toast_state.toasts;
                let show_history_panel = panel_state.show_history_panel;
                let show_error_panel = panel_state.show_error_panel;
                let show_command_palette = panel_state.show_command_palette;
                let show_layout_customization = panel_state.show_layout_customization;

                let mut toast_service = toast_state.toast_service.write();
                Controller::handle_global_shortcuts(GlobalShortcutArgs {
                    evt: &evt,
                    global_radio: &mut global_radio,
                    command_history_radio: &mut command_history_radio,
                    theme_radio: &mut theme_radio,
                    toasts,
                    notification_service: toast_service.notification_service(),
                    show_history_panel,
                    show_error_panel,
                    show_command_palette,
                    show_layout_customization,
                });
            },
            {children}
        }
    }
}

/// Component that provides the application shell with theme and service providers
#[component]
fn ApplicationShell(children: Element) -> Element {
    #[cfg(target_arch = "wasm32")]
    tracing::trace!("ApplicationShell rendering");

    rsx! {
        // Load CSS assets using static Asset variables
        document::Stylesheet { href: CSS_UTILITIES }
        document::Stylesheet { href: CSS_COMPONENTS }
        document::Stylesheet { href: CSS_DIOXUS_BRIDGE }
        document::Stylesheet { href: CSS_MENU_BAR }
        document::Stylesheet { href: CSS_COMMAND_PALETTE }
        document::Stylesheet { href: CSS_TERMINAL_THEME }
        document::Stylesheet { href: CSS_PIPELINE_CANVAS }
        document::Stylesheet { href: CSS_VISUAL_MAPPING_EDITOR }

        // Load primitive component CSS
        document::Stylesheet { href: CSS_TERMINAL_BUTTON }
        document::Stylesheet { href: CSS_TERMINAL_INPUT }
        document::Stylesheet { href: CSS_TERMINAL_SELECT }
        document::Stylesheet { href: CSS_TERMINAL_TEXTAREA }
        document::Stylesheet { href: CSS_CHECKBOX }
        document::Stylesheet { href: CSS_DIALOG }
        document::Stylesheet { href: CSS_SELECT }

        // Provide keyboard service
        KeyboardServiceProvider {
            keybindings_path: Some("keybindings.ncl".to_string()),

            div {
                class: "app-root",
                "data-testid": "app-root",

                // Provide flexible docking service context (removed ThemeProvider to fix terminal theme conflict)
                services::flexible_docking_service::FlexibleDockingProvider {
                    {children}
                }
            }
        }
    }
}

/// Renders the main application UI structure
fn render_application_ui(
    app_state: ApplicationState,
    panel_state: PanelVisibilityState,
    toast_state: ToastState,
) -> Element {
    #[cfg(target_arch = "wasm32")]
    tracing::trace!("render_application_ui called");

    rsx! {
        ApplicationShell {
            KeyboardHandler {
                app_state: app_state.clone(),
                panel_state: panel_state.clone(),
                toast_state: toast_state.clone(),

                ApplicationLayout {
                    app_state: app_state.clone(),
                    panel_state: panel_state.clone(),
                    toast_state: toast_state.clone(),
                }
            }
        }
    }
}

/// Component that renders the main application layout
#[component]
fn ApplicationLayout(
    app_state: ApplicationState,
    panel_state: PanelVisibilityState,
    toast_state: ToastState,
) -> Element {
    #[cfg(target_arch = "wasm32")]
    tracing::trace!("ApplicationLayout: rendering FlexibleDockingLayout");

    // Provide command palette signal as context so MenuBarPanel can access it
    use_context_provider(|| panel_state.show_command_palette);

    rsx! {
        // Use the flexible layout system - everything is inside it including menu bar
        components::layout::FlexibleDockingLayout {}

        components::status_bar::StatusBar {}

        {render_overlay_panels(app_state, panel_state, toast_state)}
    }
}

/// Renders all overlay panels (history, validation, error, toasts)
fn render_overlay_panels(
    app_state: ApplicationState,
    panel_state: PanelVisibilityState,
    toast_state: ToastState,
) -> Element {
    // Capture individual signals for closures
    let mut show_advanced_validation = panel_state.show_advanced_validation_panel;
    let mut show_error = panel_state.show_error_panel;

    // Read pipeline state for validation panel
    let pipeline_state = (*app_state.global_radio.read()).clone();
    debug_assert!(pipeline_state.pipeline.len() <= pipeline_state.pipeline.capacity());
    debug_assert!(pipeline_state
        .pipeline
        .iter()
        .all(|node| !node.id.is_empty()));

    rsx! {
        // Command History Panel overlay
        crate::components::command::history::panel::View {
            command_history_radio: app_state.command_history_radio,
            global_radio: app_state.global_radio,
            show_panel: panel_state.show_history_panel,
        }

        // Advanced Validation Panel overlay
        AdvancedValidationPanel {
            is_panel_visible: (*panel_state.show_advanced_validation_panel)(),
            pipeline_name: "Current Pipeline".to_string(),
            available_columns: seaglass_viewmodel::display::pipeline_queries::get_available_columns(&pipeline_state),
            available_pipelines: vec!["Current Pipeline".to_string()],
            on_close: move |_| show_advanced_validation.set(false),
            on_rule_created: move |_rule| {
                // Handle rule creation
                tracing::info!("Advanced validation rule created");
            },
            on_rule_updated: move |_rule| {
                // Handle rule update
                tracing::info!("Advanced validation rule updated");
            },
            on_rule_deleted: move |_rule_id| {
                // Handle rule deletion
                tracing::info!("Advanced validation rule deleted");
            },
        }

        // Error Panel
        ErrorPanel {
            is_panel_visible: (*panel_state.show_error_panel)(),
            on_close: move |_| show_error.set(false),
            pipeline_radio: app_state.global_radio,
        }

        AgentPanel {
            pipeline_radio: app_state.global_radio,
            show_panel: panel_state.show_agent_panel,
        }

        // Command Palette
        crate::components::command::palette::view::View {
            visible: panel_state.show_command_palette,
            global_radio: app_state.global_radio,
            command_history_radio: app_state.command_history_radio,
            show_layout_customization: Some(panel_state.show_layout_customization),
        }

        // Layout Customization Panel
        if (*panel_state.show_layout_customization)() {
            LayoutCustomizationPanel {
                visible: panel_state.show_layout_customization,
            }
        }

        // Toast notifications
        crate::components::toast::ToastContainer {
            toasts: toast_state.toasts
        }
    }
}
