#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter uses an explicit Rats alias and established prop names to keep the legacy Slider API unambiguous"
    )
)]
//! Legacy terminal slider API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_widgets::Slider as MeteoriteSlider;

const DEFAULT_SLIDER_MIN: f64 = 0.0;
const DEFAULT_SLIDER_MAX: f64 = 100.0;
const DEFAULT_SLIDER_STEP: f64 = 1.0;

#[derive(PartialEq, Props, Clone)]
pub struct TerminalSliderProps {
    pub value: Signal<f64>,
    #[props(optional)]
    pub min: Option<f64>,
    #[props(optional)]
    pub max: Option<f64>,
    #[props(optional)]
    pub step: Option<f64>,
    #[props(optional)]
    pub disabled: Option<bool>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn TerminalSlider(props: TerminalSliderProps) -> Element {
    let value_for_projection = props.value;
    let mut value_for_callback = props.value;
    let value = use_memo(move || Some(*value_for_projection.read()));
    let is_disabled = props.disabled.unwrap_or(false);
    let disabled = use_memo(move || is_disabled);

    rsx! {
        div { "data-testid": props.testid.unwrap_or_default(),
            MeteoriteSlider {
                value,
                min: props.min.unwrap_or(DEFAULT_SLIDER_MIN),
                max: props.max.unwrap_or(DEFAULT_SLIDER_MAX),
                step: props.step.unwrap_or(DEFAULT_SLIDER_STEP),
                disabled,
                class: "slider",
                on_value_change: move |value| value_for_callback.set(value),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_defaults_define_a_non_empty_range() {
        assert!(DEFAULT_SLIDER_MIN < DEFAULT_SLIDER_MAX);
        assert!(DEFAULT_SLIDER_STEP > DEFAULT_SLIDER_MIN);
    }
}
