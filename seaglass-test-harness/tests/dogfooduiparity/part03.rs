#[test]
fn dogfood_ui_negative_contract_preserves_support_boundaries() {
    let negative_contract = seaglass_runtime_fixtures::dogfood_ui_negative_fail_closed_contract();
    let smoke_contract = seaglass_runtime_fixtures::dogfood_ui_smoke_contract();
    assert!(
        smoke_contract
            .unsupported_browser_differences
            .iter()
            .any(|difference| difference.contains(UNSUPPORTED_HOST_EXPORT)),
        "smoke contract must still exclude host-filesystem export support"
    );
    assert!(
        negative_contract
            .cases
            .iter()
            .any(|case| case.unsupported_claim.contains(UNSUPPORTED_HOST_EXPORT)),
        "negative contract must exercise host-filesystem export as unsupported"
    );
    assert!(
        negative_contract
            .cases
            .iter()
            .all(|case| !case.unsupported_claim.contains(UNSUPPORTED_PRODUCTION)),
        "negative UI cases must not imply public-production support"
    );
}

#[test]
fn dogfood_ui_unsupported_differences_are_explicit() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_smoke_contract();
    assert!(
        contract
            .unsupported_browser_differences
            .iter()
            .any(|difference| difference.contains("host-filesystem export")),
        "native/browser parity exclusions must be named in the shared contract"
    );
}
