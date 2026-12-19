use super::{ProviderEndpointSpec, free_text_contains_inline_credentials};

#[test]
fn prose_basic_labels_do_not_become_credentials() {
    for label in [
        "Basic Data Processing",
        "basic processing",
        "Basic",
        "notBasic dXNlcjpwYXNz",
        "Basic ZGF0YQ==",
    ] {
        assert!(!free_text_contains_inline_credentials(label), "{label}");
    }
    assert!(ProviderEndpointSpec::value_contains_inline_credentials(
        "Basic Data Processing"
    ));
}

#[test]
fn prose_screening_rejects_encoded_basic_credentials_and_inline_authority() {
    for text in [
        "Basic dXNlcjpwYXNz",
        "authorization: bAsIc\tdTo= denied",
        "request Basic Og== rejected",
        "Basic dXNlcjpzZWNyZXQ=",
        "request Basic dXNlcjpwYXNz, denied",
        "request Basic \"dXNlcjpwYXNz\" denied",
        "Basic Oh==",
        "Basic dTp=",
        "Bearer opaque-value",
        "password = violet-anvil",
        "request https://user:pass@host failed",
        "request https%3A%2F%2Fuser%3Apass%40host failed",
    ] {
        assert!(free_text_contains_inline_credentials(text), "{text}");
    }
}

#[test]
fn prose_basic_screening_requires_complete_base64() {
    for text in [
        "Basic dXNlcjpwYXNz====",
        "Basic dTo=YWJj",
        "Basic dXNlcjp",
        "Basic Og=+",
    ] {
        assert!(!free_text_contains_inline_credentials(text), "{text}");
    }
}
