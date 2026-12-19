//! Profile stats row — renders per-column statistics beneath the table header.
//!
//! RSX only. All computation done in seaglass_viewmodel::display::column_profile_logic.

use dioxus::prelude::*;
use seaglass_viewmodel::display::column_profile_logic::{ColumnProfile, format_statistic};

/// A single row of per-column stats, rendered as a grid of stat cards.
#[component]
pub fn ProfileStatsRow(profiles: Vec<ColumnProfile>) -> Element {
    rsx! {
        div {
            class: "profile-stats-row",
            "data-testid": "profile-stats-row",
            // Index column placeholder
            div {
                class: "profile-stat-cell profile-stat-index",
                span { class: "profile-stat-label", "PROFILE" }
            }
            for profile in profiles.iter() {
                div {
                    key: "profile-{profile.column_name}",
                    class: "profile-stat-cell",
                    "data-testid": "profile-stat-{profile.column_name}",

                    div { class: "profile-stat-line",
                        span { class: "profile-stat-label", "type " }
                        span { class: "profile-stat-value", "{profile.dtype}" }
                    }
                    div { class: "profile-stat-line",
                        span { class: "profile-stat-label", "null " }
                        span { class: "profile-stat-value",
                            "{profile.null_count} ({profile.null_pct:.1}%)"
                        }
                    }
                    div { class: "profile-stat-line",
                        span { class: "profile-stat-label", "uniq " }
                        span { class: "profile-stat-value", "{profile.unique_count}" }
                    }
                    {profile.min.as_ref().map(|min| {
                        let max = profile.max.as_deref().unwrap_or("-");
                        rsx! {
                            div { class: "profile-stat-line",
                                span { class: "profile-stat-label", "range " }
                                span { class: "profile-stat-value", "{min} .. {max}" }
                            }
                        }
                    })}
                    {profile.mean.map(|m| {
                        let mean = format_statistic(m);
                        rsx! {
                            div { class: "profile-stat-line",
                                span { class: "profile-stat-label", "mean " }
                                span { class: "profile-stat-value", "{mean}" }
                            }
                        }
                    })}
                    {profile.top_value.as_ref().map(|top| {
                        rsx! {
                            div { class: "profile-stat-line",
                                span { class: "profile-stat-label", "top " }
                                span { class: "profile-stat-value",
                                    "\"{top}\" (x{profile.top_freq})"
                                }
                            }
                        }
                    })}
                }
            }
        }
    }
}
