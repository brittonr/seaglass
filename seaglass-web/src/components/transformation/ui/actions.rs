//! Transformation action button rendering.

use dioxus::prelude::*;

pub(crate) fn render(args: super::ActionArgs) -> Element {
    let super::ActionArgs {
        is_enabled,
        toggle_handler,
        move_up_handler,
        move_down_handler,
        duplicate_handler,
        remove_handler,
    } = args;
    debug_assert!(matches!(is_enabled, true | false));
    debug_assert!(std::mem::size_of_val(&toggle_handler) > 0);

    rsx! {
        div { class: "transformation-actions flex justify-between mt-3 pt-3 border-t",
            div { class: "flex gap-1",
                button {
                    class: "btn btn-sm btn-icon",
                    onclick: toggle_handler,
                    title: if is_enabled { "Disable" } else { "Enable" },
                    seaglass_ui::components::Icon {
                        icon: if is_enabled {
                            seaglass_ui::components::icons::IconName::Pause
                        } else {
                            seaglass_ui::components::icons::IconName::Play
                        },
                        dimension_px: seaglass_ui::components::icons::IconSize::Small,
                    }
                }

                button {
                    class: "btn btn-sm btn-icon",
                    onclick: move_up_handler,
                    title: "Move Up",
                    seaglass_ui::components::Icon {
                        icon: seaglass_ui::components::icons::IconName::ArrowUp,
                        dimension_px: seaglass_ui::components::icons::IconSize::Small,
                    }
                }

                button {
                    class: "btn btn-sm btn-icon",
                    onclick: move_down_handler,
                    title: "Move Down",
                    seaglass_ui::components::Icon {
                        icon: seaglass_ui::components::icons::IconName::ArrowDown,
                        dimension_px: seaglass_ui::components::icons::IconSize::Small,
                    }
                }

                button {
                    class: "btn btn-sm btn-icon",
                    onclick: duplicate_handler,
                    title: "Duplicate",
                    seaglass_ui::components::Icon {
                        icon: seaglass_ui::components::icons::IconName::Copy,
                        dimension_px: seaglass_ui::components::icons::IconSize::Small,
                    }
                }
            }

            button {
                class: "btn btn-sm btn-danger btn-icon",
                "data-testid": "transform-remove-button",
                onclick: remove_handler,
                title: "Remove",
                seaglass_ui::components::Icon {
                    icon: seaglass_ui::components::icons::IconName::Delete,
                    dimension_px: seaglass_ui::components::icons::IconSize::Small,
                }
            }
        }
    }
}
