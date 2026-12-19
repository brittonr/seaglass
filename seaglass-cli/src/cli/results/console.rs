//! Neutralizing data-derived text before it reaches a console or a log line.
//!
//! Cell values and column names come from input files. Printed raw, a newline
//! forges a log line and an escape sequence rewrites the terminal, so unsafe
//! characters render as visible escapes instead.

/// Characters that must not reach a console or log line verbatim: C0 and C1
/// controls (ESC, newlines, NUL, ...) and the Unicode line and paragraph
/// separators.
const fn is_unsafe_char(character: char) -> bool {
    character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')
}

/// Render `text` on one line without terminal escape sequences: unsafe
/// characters become Rust-style escapes such as `\n` and `\u{1b}`, and all other
/// text, including non-ASCII, is returned unchanged without allocating.
pub(crate) fn escape_control_chars(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.chars().any(is_unsafe_char) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if is_unsafe_char(character) {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    std::borrow::Cow::Owned(escaped)
}

fn escape_in_place(text: &mut String) {
    if let std::borrow::Cow::Owned(escaped) = escape_control_chars(text) {
        *text = escaped;
    }
}

/// Escape the data-derived text of each column profile so the printed table keeps
/// one line per column.
pub(crate) fn escape_profile_text(
    profiles: &mut [seaglass_display_model::column_profile_logic::ColumnProfile],
) {
    for profile in profiles {
        escape_in_place(&mut profile.column_name);
        for text in [&mut profile.min, &mut profile.max, &mut profile.top_value]
            .into_iter()
            .flatten()
        {
            escape_in_place(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{escape_control_chars, escape_profile_text};

    #[test]
    fn control_characters_become_visible_escapes() {
        assert_eq!(escape_control_chars("a\nb\rc\td"), "a\\nb\\rc\\td");
        assert_eq!(escape_control_chars("\u{1b}[2J\u{7}"), "\\u{1b}[2J\\u{7}");
        assert_eq!(
            escape_control_chars("nul\u{0}del\u{7f}nel\u{85}"),
            "nul\\u{0}del\\u{7f}nel\\u{85}"
        );
        assert_eq!(
            escape_control_chars("line\u{2028}sep\u{2029}"),
            "line\\u{2028}sep\\u{2029}"
        );
    }

    #[test]
    fn printable_text_is_returned_untouched() {
        for text in [
            "",
            "plain",
            "café",
            "東京",
            "emoji 🙂",
            "quote \" and \\ backslash",
        ] {
            assert!(
                matches!(escape_control_chars(text), std::borrow::Cow::Borrowed(_)),
                "{text:?} should not allocate"
            );
        }
    }

    #[test]
    fn profile_text_is_escaped_in_place() {
        let mut profiles = vec![
            seaglass_display_model::column_profile_logic::ColumnProfile {
                column_name: "na\nme".to_string(),
                dtype: "str".to_string(),
                row_count: 2,
                null_count: 0,
                null_pct: 0.0,
                unique_count: 2,
                min: Some("\u{1b}[2Jlow".to_string()),
                max: Some("high\r".to_string()),
                mean: None,
                top_value: Some("clean".to_string()),
                top_freq: 1,
            },
        ];

        escape_profile_text(&mut profiles);

        assert_eq!(profiles[0].column_name, "na\\nme");
        assert_eq!(profiles[0].min.as_deref(), Some("\\u{1b}[2Jlow"));
        assert_eq!(profiles[0].max.as_deref(), Some("high\\r"));
        assert_eq!(profiles[0].top_value.as_deref(), Some("clean"));
    }
}
