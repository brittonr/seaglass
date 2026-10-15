use super::*;

#[test]
fn self_test_accepts_required_markers() {
    selfcheck::run().expect("self-test markers should be present");
}

#[test]
fn default_readme_preserves_non_promoting_boundary() {
    let readme = assets::readme();
    assert!(readme.contains("production_supported=false"));
    assert!(readme.contains("eligible_for_promotion=false"));
}

#[test]
fn missing_marker_is_rejected() {
    let error = selfcheck::require_marker(selfcheck::MarkerCheck {
        haystack: "haystack",
        needle: "needle",
    })
    .expect_err("marker should be missing");
    assert!(error.to_string().contains("needle"));
}
