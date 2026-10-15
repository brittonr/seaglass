//! Nickel syntax highlighting — pure lexer producing colored spans.
//!
//! Functional core: no I/O, no framework dependencies.
//! Produces `Vec<HighlightSpan>` for rendering by any UI layer.

/// Kind of syntax element for coloring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanKind {
    Keyword,
    String,
    Number,
    Comment,
    Punctuation,
    Identifier,
    Operator,
}

impl SpanKind {
    /// CSS class name for this span kind.
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Keyword => "ncl-keyword",
            Self::String => "ncl-string",
            Self::Number => "ncl-number",
            Self::Comment => "ncl-comment",
            Self::Punctuation => "ncl-punctuation",
            Self::Identifier => "ncl-identifier",
            Self::Operator => "ncl-operator",
        }
    }
}

/// A span of highlighted text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSpan {
    pub text: String,
    pub kind: SpanKind,
}

const KEYWORDS: &[&str] = &[
    "let",
    "in",
    "fun",
    "if",
    "then",
    "else",
    "import",
    "match",
    "default",
    "optional",
    "true",
    "false",
    "null",
    "forall",
    "merge",
    "doc",
    "force",
    "not_exported",
    "priority",
];

const ONE_BYTE: usize = 1;
const TWO_BYTES: usize = 2;
const ESCAPED_CHAR_BYTES: usize = TWO_BYTES;
const TWO_CHAR_OPERATOR_BYTES: usize = TWO_BYTES;
const MULTILINE_STRING_PREFIX_BYTES: usize = 3;

const _: () = assert!(!KEYWORDS.is_empty());
const _: () = assert!(ESCAPED_CHAR_BYTES == TWO_CHAR_OPERATOR_BYTES);
const _: () = assert!(MULTILINE_STRING_PREFIX_BYTES > TWO_CHAR_OPERATOR_BYTES);

struct NickelLexer<'a> {
    source: &'a str,
    bytes: &'a [u8],
    pos: usize,
    spans: Vec<HighlightSpan>,
}

impl<'a> NickelLexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            bytes: source.as_bytes(),
            pos: 0,
            spans: Vec::new(),
        }
    }

    fn lex(mut self) -> Vec<HighlightSpan> {
        while self.pos < self.bytes.len() {
            if self.try_consume_next_span() {
                continue;
            }

            self.consume_utf8_fallback();
        }

        self.spans
    }

    fn try_consume_next_span(&mut self) -> bool {
        debug_assert!(self.pos < self.bytes.len());
        debug_assert!(self.source.is_char_boundary(self.pos));

        if self.try_consume_comment() {
            return true;
        }
        if self.try_consume_string() {
            return true;
        }
        if self.try_consume_multiline_string() {
            return true;
        }
        if self.try_consume_number() {
            return true;
        }
        if self.try_consume_identifier_or_keyword() {
            return true;
        }
        if self.try_consume_two_char_operator() {
            return true;
        }
        if self.try_consume_single_char_operator() {
            return true;
        }
        if self.try_consume_punctuation() {
            return true;
        }
        self.try_consume_whitespace()
    }

    fn current_byte(&self) -> u8 {
        debug_assert!(self.pos < self.bytes.len());
        self.bytes[self.pos]
    }

    fn advance(&mut self, n: usize) {
        debug_assert!(n > 0, "lexer must advance by at least one byte");
        debug_assert!(self.pos <= self.bytes.len());

        self.pos = self.pos.saturating_add(n);

        debug_assert!(self.pos <= self.bytes.len());
    }

    fn push_span(&mut self, start: usize, kind: SpanKind) {
        debug_assert!(start < self.pos, "span start must precede lexer position");
        debug_assert!(
            self.pos <= self.bytes.len(),
            "lexer position must stay in bounds"
        );

        self.spans.push(HighlightSpan {
            text: self.source[start..self.pos].to_string(),
            kind,
        });
    }

    fn try_consume_comment(&mut self) -> bool {
        if self.current_byte() != b'#' {
            return false;
        }

        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
            self.advance(ONE_BYTE);
        }
        self.push_span(start, SpanKind::Comment);
        true
    }

    fn try_consume_string(&mut self) -> bool {
        if self.current_byte() != b'"' {
            return false;
        }

        let start = self.pos;
        self.advance(ONE_BYTE);
        while self.pos < self.bytes.len() && self.bytes[self.pos] != b'"' {
            if self.bytes[self.pos] == b'\\' {
                let next = self.pos.saturating_add(ONE_BYTE);
                if next < self.bytes.len() {
                    self.advance(ESCAPED_CHAR_BYTES);
                } else {
                    self.advance(ONE_BYTE);
                }
            } else {
                self.advance(ONE_BYTE);
            }
        }
        if self.pos < self.bytes.len() {
            self.advance(ONE_BYTE);
        }
        self.push_span(start, SpanKind::String);
        true
    }

    fn try_consume_multiline_string(&mut self) -> bool {
        if self.current_byte() != b'm' {
            return false;
        }

        let end = self.pos.saturating_add(MULTILINE_STRING_PREFIX_BYTES);
        if end > self.bytes.len() {
            return false;
        }

        let percent = self.pos.saturating_add(ONE_BYTE);
        if self.bytes[percent] != b'%' {
            return false;
        }

        let quote = self.pos.saturating_add(TWO_BYTES);
        if self.bytes[quote] != b'"' {
            return false;
        }

        let start = self.pos;
        self.advance(MULTILINE_STRING_PREFIX_BYTES);
        while self.pos.saturating_add(ONE_BYTE) < self.bytes.len() {
            if self.bytes[self.pos] == b'"' {
                let next = self.pos.saturating_add(ONE_BYTE);
                if self.bytes[next] == b'%' {
                    self.advance(TWO_BYTES);
                    break;
                }
            }
            self.advance(ONE_BYTE);
        }
        self.push_span(start, SpanKind::String);
        true
    }

    fn try_consume_number(&mut self) -> bool {
        let ch = self.current_byte();
        let next = self.pos.saturating_add(ONE_BYTE);
        let has_digit_after_minus = next < self.bytes.len() && self.bytes[next].is_ascii_digit();
        if !ch.is_ascii_digit() {
            if ch != b'-' {
                return false;
            }
            if !has_digit_after_minus {
                return false;
            }
        }

        let start = self.pos;
        if ch == b'-' {
            self.advance(ONE_BYTE);
        }
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.advance(ONE_BYTE);
        }
        self.try_consume_decimal_fraction();
        self.try_consume_exponent();

        self.push_span(start, SpanKind::Number);
        true
    }

    fn try_consume_decimal_fraction(&mut self) {
        if self.pos >= self.bytes.len() {
            return;
        }
        if self.bytes[self.pos] != b'.' {
            return;
        }

        let next = self.pos.saturating_add(ONE_BYTE);
        if next >= self.bytes.len() {
            return;
        }
        if !self.bytes[next].is_ascii_digit() {
            return;
        }

        self.advance(ONE_BYTE);
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.advance(ONE_BYTE);
        }
    }

    fn try_consume_exponent(&mut self) {
        if self.pos >= self.bytes.len() {
            return;
        }
        if !matches!(self.bytes[self.pos], b'e' | b'E') {
            return;
        }

        self.advance(ONE_BYTE);
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
            self.advance(ONE_BYTE);
        }
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.advance(ONE_BYTE);
        }
    }

    fn try_consume_identifier_or_keyword(&mut self) -> bool {
        let ch = self.current_byte();
        if !ch.is_ascii_alphabetic() && ch != b'_' {
            return false;
        }

        let start = self.pos;
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
        {
            self.advance(ONE_BYTE);
        }

        let word = &self.source[start..self.pos];
        let kind = if KEYWORDS.contains(&word) {
            SpanKind::Keyword
        } else {
            SpanKind::Identifier
        };
        self.push_span(start, kind);
        true
    }

    fn try_consume_two_char_operator(&mut self) -> bool {
        if !self.current_byte().is_ascii() {
            return false;
        }

        let next = self.pos.saturating_add(ONE_BYTE);
        if next >= self.bytes.len() {
            return false;
        }
        if !self.bytes[next].is_ascii() {
            return false;
        }

        let end = self.pos.saturating_add(TWO_CHAR_OPERATOR_BYTES);
        let two = &self.source[self.pos..end];
        if !matches!(two, "=>" | "==" | "!=" | ">=" | "<=" | "::" | "++") {
            return false;
        }

        let start = self.pos;
        self.advance(TWO_CHAR_OPERATOR_BYTES);
        self.push_span(start, SpanKind::Operator);
        true
    }

    fn try_consume_single_char_operator(&mut self) -> bool {
        if !matches!(
            self.current_byte(),
            b'=' | b'|' | b'&' | b'+' | b'-' | b'*' | b'/' | b'%' | b'<' | b'>' | b'!'
        ) {
            return false;
        }

        let start = self.pos;
        self.advance(ONE_BYTE);
        self.push_span(start, SpanKind::Operator);
        true
    }

    fn try_consume_punctuation(&mut self) -> bool {
        if !matches!(
            self.current_byte(),
            b'{' | b'}' | b'[' | b']' | b'(' | b')' | b',' | b':' | b'.' | b';' | b'@'
        ) {
            return false;
        }

        let start = self.pos;
        self.advance(ONE_BYTE);
        self.push_span(start, SpanKind::Punctuation);
        true
    }

    fn try_consume_whitespace(&mut self) -> bool {
        if !self.current_byte().is_ascii_whitespace() {
            return false;
        }

        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.advance(ONE_BYTE);
        }
        self.push_span(start, SpanKind::Identifier);
        true
    }

    fn consume_utf8_fallback(&mut self) {
        let start = self.pos;
        let n = self.source[self.pos..]
            .chars()
            .next()
            .map_or(ONE_BYTE, char::len_utf8);
        self.advance(n);
        self.push_span(start, SpanKind::Identifier);
    }
}

/// Highlight Nickel source into a sequence of spans.
///
/// Best-effort lexer — handles common cases (keywords, strings, comments,
/// numbers, operators). Does not handle multiline string interpolation
/// or all Nickel edge cases.
pub fn highlight_nickel(source: &str) -> Vec<HighlightSpan> {
    NickelLexer::new(source).lex()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input() {
        assert!(highlight_nickel("").is_empty());
    }

    #[test]
    fn keyword_detection() {
        let spans = highlight_nickel("let x = 42 in x");
        assert_eq!(spans[0].kind, SpanKind::Keyword);
        assert_eq!(spans[0].text, "let");
    }

    #[test]
    fn string_literal() {
        let spans = highlight_nickel(r#""hello world""#);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].kind, SpanKind::String);
        assert_eq!(spans[0].text, r#""hello world""#);
    }

    #[test]
    fn string_with_escape() {
        let spans = highlight_nickel(r#""hello \"world\"""#);
        assert_eq!(spans[0].kind, SpanKind::String);
    }

    #[test]
    fn integer_number() {
        let spans = highlight_nickel("42");
        assert_eq!(spans[0].kind, SpanKind::Number);
        assert_eq!(spans[0].text, "42");
    }

    #[test]
    fn float_number() {
        let spans = highlight_nickel("3.14");
        assert_eq!(spans[0].kind, SpanKind::Number);
        assert_eq!(spans[0].text, "3.14");
    }

    #[test]
    fn negative_number() {
        let spans = highlight_nickel("-5");
        assert_eq!(spans[0].kind, SpanKind::Number);
        assert_eq!(spans[0].text, "-5");
    }

    #[test]
    fn comment() {
        let spans = highlight_nickel("# this is a comment\nx");
        assert_eq!(spans[0].kind, SpanKind::Comment);
        assert!(spans[0].text.starts_with('#'));
    }

    #[test]
    fn identifier() {
        let spans = highlight_nickel("my_var");
        assert_eq!(spans[0].kind, SpanKind::Identifier);
        assert_eq!(spans[0].text, "my_var");
    }

    #[test]
    fn multi_char_operator() {
        let spans = highlight_nickel("=>");
        assert_eq!(spans[0].kind, SpanKind::Operator);
        assert_eq!(spans[0].text, "=>");
    }

    #[test]
    fn single_char_operator() {
        let spans = highlight_nickel("+");
        assert_eq!(spans[0].kind, SpanKind::Operator);
    }

    #[test]
    fn punctuation() {
        let spans = highlight_nickel("{");
        assert_eq!(spans[0].kind, SpanKind::Punctuation);
    }

    #[test]
    fn all_keywords_recognized() {
        for kw in KEYWORDS {
            let spans = highlight_nickel(kw);
            assert_eq!(
                spans[0].kind,
                SpanKind::Keyword,
                "keyword not recognized: {kw}"
            );
        }
    }

    #[test]
    fn mixed_expression() {
        let spans = highlight_nickel("let x = 10 + 20 in x");
        let kinds: Vec<_> = spans
            .iter()
            .filter(|s| s.kind != SpanKind::Identifier || !s.text.trim().is_empty())
            .map(|s| s.kind)
            .collect();
        assert!(kinds.contains(&SpanKind::Keyword));
        assert!(kinds.contains(&SpanKind::Number));
        assert!(kinds.contains(&SpanKind::Operator));
    }

    #[test]
    fn span_text_concatenation_preserves_source() {
        let source = "let x = 42 in x + 1";
        let spans = highlight_nickel(source);
        let reconstructed: String = spans.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(reconstructed, source);
    }

    #[test]
    fn css_class_all_variants() {
        assert_eq!(SpanKind::Keyword.css_class(), "ncl-keyword");
        assert_eq!(SpanKind::String.css_class(), "ncl-string");
        assert_eq!(SpanKind::Number.css_class(), "ncl-number");
        assert_eq!(SpanKind::Comment.css_class(), "ncl-comment");
        assert_eq!(SpanKind::Punctuation.css_class(), "ncl-punctuation");
        assert_eq!(SpanKind::Identifier.css_class(), "ncl-identifier");
        assert_eq!(SpanKind::Operator.css_class(), "ncl-operator");
    }

    #[test]
    fn multiline_string() {
        let spans = highlight_nickel(r#"m%"hello"%"#);
        assert_eq!(spans[0].kind, SpanKind::String);
    }

    #[test]
    fn number_with_exponent() {
        let spans = highlight_nickel("1e10");
        assert_eq!(spans[0].kind, SpanKind::Number);
        assert_eq!(spans[0].text, "1e10");
    }
}
