//! Sensitive column-name policy: the marker list and its matching rules.
//!
//! Kept beside `redaction.rs` so every console surface agrees on what counts as
//! sensitive without growing the diagnostics module past its file-length budget.

use alloc::borrow::Cow;

/// Short credentials matched as whole names: a `pin` substring would hit `mapping`/`shipping`.
const SENSITIVE_EXACT_NAMES: &[&str] = &["pin", "otp", "dob"];

/// Columns whose values are masked on console surfaces.
const SENSITIVE_COLUMN_MARKERS: &[&str] = &[
    "password",
    "passwd",
    "token",
    "secret",
    "api_key",
    "apikey",
    "private_key",
    "authorization",
    "cookie",
    "ssn",
    "social_security",
    "credit_card",
    "card_number",
    "cvv",
    "cvc",
    "pin_code",
    "pin_number",
    "passport",
    "iban",
    "account_number",
    "routing_number",
    "national_id",
    "bank_account",
];

/// Whether a column name looks like it holds credentials or identifiers.
pub fn is_sensitive_column_name(name: &str) -> bool {
    if SENSITIVE_EXACT_NAMES
        .iter()
        .any(|exact| name.as_bytes().eq_ignore_ascii_case(exact.as_bytes()))
    {
        return true;
    }
    let normalized = normalized_column_name(name);
    let normalized = normalized.as_bytes();
    SENSITIVE_COLUMN_MARKERS.iter().any(|marker| {
        let marker = marker.as_bytes();
        marker.len() <= normalized.len()
            && normalized
                .windows(marker.len())
                .any(|window| window.eq_ignore_ascii_case(marker))
    })
}

/// Replace ASCII separators with `_` so a header such as `Credit Card Number` or
/// `API-Key` matches the `credit_card` / `api_key` markers; non-ASCII text is kept.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "separator normalization returns a borrowed Cow on the fast path and allocates only when a separator is present"
    )
)]
fn normalized_column_name(name: &str) -> Cow<'_, str> {
    if name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Cow::Borrowed(name);
    }
    Cow::Owned(
        name.chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || character == '_' || !character.is_ascii() {
                    character
                } else {
                    '_'
                }
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn common_credentials_and_identifiers_are_sensitive() {
        for name in [
            "password",
            "user_passwd",
            "apiKey",
            "private_key_pem",
            "authorization",
            "session_cookie",
            "ssn",
            "customer_ssn",
            "social_security_number",
            "credit_card",
            "card_number",
            "cvv",
            "cvc_code",
            "refresh_token",
            "pin_code",
            "pin_number",
            "passport_number",
            "iban",
            "account_number",
            "routing_number",
            "national_id",
            "bank_account",
        ] {
            assert!(
                super::is_sensitive_column_name(name),
                "{name} should redact"
            );
        }
    }

    #[test]
    fn separator_variants_of_sensitive_names_still_redact() {
        for name in [
            "Credit Card Number",
            "credit-card",
            "API Key",
            "api-key",
            "social-security-number",
            "account-number",
            "pin code",
            "Bank Account",
            "Private Key PEM",
        ] {
            assert!(
                super::is_sensitive_column_name(name),
                "{name} should redact"
            );
        }
        for name in ["cardinality", "key_id", "mapping", "shipping"] {
            assert!(
                !super::is_sensitive_column_name(name),
                "{name} should stay visible"
            );
        }
    }

    #[test]
    fn short_credential_names_match_only_as_whole_names() {
        for (name, expected) in [
            ("pin", true), ("PIN", true), ("otp", true), ("dob", true),
            ("mapping", false), ("shipping", false), ("hotpot", false), ("harpin", false),
        ] {
            assert_eq!(super::is_sensitive_column_name(name), expected, "{name}");
        }
    }

    #[test]
    fn ordinary_column_names_stay_visible() {
        for name in ["name", "score", "key_id", "cardinality", "age"] {
            assert!(
                !super::is_sensitive_column_name(name),
                "{name} should not redact"
            );
        }
    }
}
