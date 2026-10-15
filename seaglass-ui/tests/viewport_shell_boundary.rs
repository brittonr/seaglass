const PURE_VIEWPORT_SOURCE: &str = include_str!("../src/traits/viewport.rs");
const TRAITS_MOD_SOURCE: &str = include_str!("../src/traits/mod.rs");
const WEB_PROVIDER_COMPAT_REEXPORT: &str = "pub use crate::layout::WebViewportProvider;";
const LEGACY_DIMENSIONS_COMPAT_REEXPORT: &str =
    "pub use crate::layout::get_legacy_viewport_dimensions as get_viewport_dimensions;";
const FORBIDDEN_VIEWPORT_CORE_TERMS: &[&str] = &[
    "web_sys",
    "wasm_bindgen",
    "js_sys",
    "window(",
    "document(",
    "Signal<",
    "use_signal",
    "use_effect",
    "std::fs",
    "std::env",
    "std::process",
    "Uuid::new_v4",
    "Utc::now",
    "Instant::now",
];
const FORBIDDEN_BROWSER_SAMPLE: &str =
    "use web_sys; fn read() { let _ = window(); } type Bad = Signal<(f32, f32)>;";

#[test]
fn pure_viewport_core_source_has_no_shell_terms() {
    let forbidden_terms = forbidden_terms_in(PURE_VIEWPORT_SOURCE);

    assert!(
        forbidden_terms.is_empty(),
        "pure viewport source contains shell terms: {forbidden_terms:?}"
    );
}

#[test]
fn pure_viewport_core_audit_rejects_browser_sample() {
    let forbidden_terms = forbidden_terms_in(FORBIDDEN_BROWSER_SAMPLE);

    assert!(forbidden_terms.contains(&"web_sys"));
    assert!(forbidden_terms.contains(&"window("));
    assert!(forbidden_terms.contains(&"Signal<"));
}

#[test]
fn traits_module_keeps_viewport_shell_compatibility_reexports() {
    assert!(TRAITS_MOD_SOURCE.contains(WEB_PROVIDER_COMPAT_REEXPORT));
    assert!(TRAITS_MOD_SOURCE.contains(LEGACY_DIMENSIONS_COMPAT_REEXPORT));
}

fn forbidden_terms_in(source: &str) -> Vec<&'static str> {
    FORBIDDEN_VIEWPORT_CORE_TERMS
        .iter()
        .copied()
        .filter(|term| source.contains(term))
        .collect()
}
