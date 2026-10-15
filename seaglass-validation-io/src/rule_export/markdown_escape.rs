//! Markdown escaping helpers for validation rule exports.
//!
//! Functional core: encode user-controlled text before inserting it into Markdown.

/// Escape user-controlled text for Markdown output.
///
/// Raw HTML delimiters are entity-encoded before Markdown delimiters are escaped so
/// exported rule data cannot introduce active HTML, headings, tables, links, code
/// spans, or list structure.
pub(crate) fn escape_markdown_text(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());

    for character in input.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '\n' | '\r' => escaped.push_str("<br>"),
            '\\' | '`' | '*' | '_' | '{' | '}' | '[' | ']' | '(' | ')' | '#' | '+' | '-' | '.'
            | '!' | '|' => {
                escaped.push('\\');
                escaped.push(character);
            }
            _ => escaped.push(character),
        }
    }

    escaped
}

#[cfg(test)]
mod tests {
    use super::escape_markdown_text;

    #[test]
    fn escape_markdown_text_encodes_html_and_markdown_delimiters() {
        let escaped = escape_markdown_text("# <script>alert(1)</script> | [link](x)");

        assert_eq!(
            escaped,
            "\\# &lt;script&gt;alert\\(1\\)&lt;/script&gt; \\| \\[link\\]\\(x\\)"
        );
    }
}
