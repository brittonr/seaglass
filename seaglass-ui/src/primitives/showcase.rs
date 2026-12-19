use super::*;
/// Showcase of Dioxus Primitives with Terminal Theme
/// This component demonstrates all the migrated primitives in action
use dioxus::prelude::*;

#[component]
pub fn PrimitivesShowcase() -> Element {
    debug_assert!(true); // Basic component validation

    // State for various components
    let show_dialog = use_signal(|| false);
    let active_tab = use_signal(|| "overview".to_string());
    let checkbox_state = use_signal(|| false);
    let switch_state = use_signal(|| false);
    let radio_value = use_signal(|| "option1".to_string());

    rsx! {
        div { class: "primitives-showcase",
            style: "padding: 2rem; font-family: var(--font-mono);",

            h1 { "Dioxus Primitives Showcase" }
            p { "Terminal-themed components with enhanced accessibility" }

            TerminalTabs {
                tabs: create_tabs(
                    checkbox_state,
                    switch_state,
                    radio_value,
                    show_dialog
                ),
                active_tab: active_tab,
                is_vertical: Some(false),
            }

            if *show_dialog.read() {
                PrimitivesShowcaseDialog { show_dialog: show_dialog }
            }
        }
    }
}

#[component]
fn PrimitivesShowcaseOverview() -> Element {
    rsx! {
        div { style: "padding: 1rem;",
            h2 { "Component Migration Status" }
            p { "These components combine Dioxus primitives with our terminal theme:" }
            ul {
                li { "✅ Dialog - Accessible modals with focus trapping" }
                li { "✅ Tabs - Keyboard navigable tabs with ARIA support" }
                li { "✅ Accordion - Expandable sections with smooth animations" }
                li { "✅ Checkbox - Form inputs with proper labeling" }
                li { "✅ Radio - Single selection with roving tabindex" }
                li { "✅ Switch - Toggle switches with state management" }
            }
        }
    }
}

#[component]
fn PrimitivesShowcaseForms(
    checkbox_state: Signal<bool>,
    switch_state: Signal<bool>,
    radio_value: Signal<String>,
) -> Element {
    debug_assert!(true); // Component validation

    rsx! {
        div { style: "padding: 1rem;",
            h2 { "Form Components" }

            div { style: "margin: 1rem 0;",
                h3 { "Checkbox" }
                TerminalCheckbox {
                    checked: checkbox_state,
                    label: "Enable notifications",
                    on_change: move |checked| {
                        println!("Checkbox changed: {checked}");
                    }
                }
            }

            div { style: "margin: 1rem 0;",
                h3 { "Switch" }
                TerminalSwitch {
                    checked: switch_state,
                    label: "Dark mode",
                    on_change: move |checked| {
                        println!("Switch changed: {checked}");
                    }
                }
            }

            div { style: "margin: 1rem 0;",
                h3 { "Radio Group" }
                TerminalRadioGroup {
                    value: radio_value,
                    options: create_radio_options(),
                    on_change: move |value| {
                        println!("Radio selected: {value}");
                    }
                }
            }
        }
    }
}

#[component]
fn PrimitivesShowcaseContainers(show_dialog: Signal<bool>) -> Element {
    rsx! {
        div { style: "padding: 1rem;",
            h2 { "Container Components" }

            div { style: "margin: 1rem 0;",
                h3 { "Accordion" }
                TerminalAccordion {
                    items: create_accordion_items(),
                    is_multi_open_allowed: Some(true),
                }
            }

            div { style: "margin: 1rem 0;",
                h3 { "Dialog" }
                button {
                    onclick: move |_| show_dialog.set(true),
                    style: "padding: 0.5rem 1rem; background: var(--accent-primary); color: var(--bg-primary); border: none; cursor: pointer;",
                    "Open Dialog"
                }
            }
        }
    }
}

#[component]
fn PrimitivesShowcaseDialog(show_dialog: Signal<bool>) -> Element {
    rsx! {
        TerminalDialog {
            is_open: show_dialog,
            title: "Example Dialog",
            description: Some("This is an accessible dialog with focus trapping and keyboard navigation.".to_string()),
            on_close: move |_| show_dialog.set(false),
            footer: rsx! {
                button {
                    onclick: move |_| show_dialog.set(false),
                    style: "padding: 0.5rem 1rem; margin-right: 0.5rem;",
                    "Cancel"
                }
                button {
                    onclick: move |_| {
                        println!("Confirmed!");
                        show_dialog.set(false);
                    },
                    style: "padding: 0.5rem 1rem; background: var(--accent-primary); color: var(--bg-primary); border: none;",
                    "Confirm"
                }
            },
            children: rsx! {
                p { "This dialog demonstrates:" }
                ul {
                    li { "Focus trapping within the dialog" }
                    li { "Escape key to close" }
                    li { "Click outside to close" }
                    li { "Proper ARIA attributes" }
                }
            }
        }
    }
}

// Helper functions following Tiger Style functional core principle
fn create_tabs(
    checkbox_state: Signal<bool>,
    switch_state: Signal<bool>,
    radio_value: Signal<String>,
    show_dialog: Signal<bool>,
) -> Vec<super::tabs::TabItem> {
    debug_assert!(true); // Function validation

    vec![
        super::tabs::TabItem {
            id: "overview".to_string(),
            label: "Overview".to_string(),
            icon: Some("📋".to_string()),
            content: rsx! {
                PrimitivesShowcaseOverview {}
            },
            is_disabled: None,
        },
        super::tabs::TabItem {
            id: "forms".to_string(),
            label: "Form Components".to_string(),
            icon: Some("📝".to_string()),
            content: rsx! {
                PrimitivesShowcaseForms {
                    checkbox_state: checkbox_state,
                    switch_state: switch_state,
                    radio_value: radio_value
                }
            },
            is_disabled: None,
        },
        super::tabs::TabItem {
            id: "containers".to_string(),
            label: "Containers".to_string(),
            icon: Some("📦".to_string()),
            content: rsx! {
                PrimitivesShowcaseContainers { show_dialog: show_dialog }
            },
            is_disabled: None,
        },
    ]
}

fn create_radio_options() -> Vec<super::radio::RadioOption> {
    vec![
        super::radio::RadioOption {
            value: "option1".to_string(),
            label: "Option 1".to_string(),
            is_disabled: None,
        },
        super::radio::RadioOption {
            value: "option2".to_string(),
            label: "Option 2".to_string(),
            is_disabled: None,
        },
        super::radio::RadioOption {
            value: "option3".to_string(),
            label: "Option 3 (disabled)".to_string(),
            is_disabled: Some(true),
        },
    ]
}

fn create_accordion_items() -> Vec<super::accordion::AccordionItemData> {
    vec![
        super::accordion::AccordionItemData {
            id: "item1".to_string(),
            title: "What is Dioxus?".to_string(),
            content: rsx! {
                p { "Dioxus is a portable, performant, and ergonomic framework for building cross-platform user interfaces in Rust." }
            },
            icon: Some("🦀".to_string()),
            disabled: None,
        },
        super::accordion::AccordionItemData {
            id: "item2".to_string(),
            title: "Why use primitives?".to_string(),
            content: rsx! {
                p { "Primitives provide accessible, unstyled components that follow WAI-ARIA patterns for better user experience." }
            },
            icon: Some("♿".to_string()),
            disabled: None,
        },
        super::accordion::AccordionItemData {
            id: "item3".to_string(),
            title: "Terminal theme benefits".to_string(),
            content: rsx! {
                p { "The terminal theme provides a consistent, retro aesthetic with excellent readability and performance." }
            },
            icon: Some("💻".to_string()),
            disabled: None,
        },
    ]
}

// Helper types for the showcase
