#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_viewmodel::display::nickel_highlight::*;

// ---------- highlight_nickel properties ----------

#[hegel::test(test_cases = 200)]
fn span_concatenation_preserves_source(tc: TestCase) {
    let source = tc.draw(text().min_size(0).max_size(200));

    let spans = highlight_nickel(&source);
    let reconstructed: String = spans.iter().map(|s| s.text.as_str()).collect();

    assert_eq!(
        reconstructed, source,
        "span texts should reconstruct the original source"
    );
}

#[hegel::test(test_cases = 200)]
fn no_empty_spans(tc: TestCase) {
    let source = tc.draw(text().min_size(1).max_size(200));

    let spans = highlight_nickel(&source);

    for (i, span) in spans.iter().enumerate() {
        assert!(
            !span.text.is_empty(),
            "span {i} has empty text, kind={:?}",
            span.kind
        );
    }
}

#[hegel::test(test_cases = 200)]
fn all_span_kinds_are_valid(tc: TestCase) {
    let source = tc.draw(text().min_size(1).max_size(200));

    let spans = highlight_nickel(&source);
    let valid_kinds = [
        SpanKind::Keyword,
        SpanKind::String,
        SpanKind::Number,
        SpanKind::Comment,
        SpanKind::Punctuation,
        SpanKind::Identifier,
        SpanKind::Operator,
    ];

    for span in &spans {
        assert!(
            valid_kinds.contains(&span.kind),
            "unexpected span kind: {:?} for text {:?}",
            span.kind,
            span.text
        );
    }
}

#[hegel::test]
fn keywords_are_detected(tc: TestCase) {
    let keywords = vec![
        "let", "in", "fun", "if", "then", "else", "import", "match", "true", "false", "null",
    ];
    let kw = tc.draw(sampled_from(keywords));

    // Surround keyword with spaces so it's isolated
    let source = format!(" {kw} ");
    let spans = highlight_nickel(&source);

    let is_keyword_detected = spans
        .iter()
        .any(|span| span.text == kw && span.kind == SpanKind::Keyword);
    assert!(
        is_keyword_detected,
        "keyword '{kw}' not detected in spans: {spans:?}"
    );
}

#[hegel::test]
fn comments_consume_to_end_of_line(tc: TestCase) {
    let comment_body = tc.draw(text().min_size(0).max_size(50));
    // Filter out newlines in the comment body
    let comment_body: String = comment_body
        .chars()
        .filter(|c| *c != '\n' && *c != '\r')
        .collect();
    let source = format!("# {comment_body}\nx");

    let spans = highlight_nickel(&source);

    let comment_span = spans.iter().find(|span| span.kind == SpanKind::Comment);
    assert!(
        comment_span.is_some(),
        "should find a comment span in: {source:?}"
    );
    let Some(comment_span) = comment_span else {
        return;
    };
    let comment_text = &comment_span.text;
    assert!(
        comment_text.starts_with('#'),
        "comment should start with #: {comment_text:?}"
    );
    assert!(
        !comment_text.contains('\n'),
        "comment should not cross newline: {comment_text:?}"
    );
}

#[hegel::test]
fn string_literals_detected(tc: TestCase) {
    let content = tc.draw(text().min_size(0).max_size(30));
    // Remove quotes and backslashes to keep the string valid
    let content: String = content
        .chars()
        .filter(|c| *c != '"' && *c != '\\')
        .collect();
    let source = format!("\"{content}\"");

    let spans = highlight_nickel(&source);

    let is_string_detected = spans.iter().any(|span| span.kind == SpanKind::String);
    assert!(
        is_string_detected,
        "should detect string literal in: {source:?}, spans: {spans:?}"
    );
}

#[hegel::test]
fn numbers_detected(tc: TestCase) {
    let n = tc.draw(integers::<i32>().min_value(0).max_value(99999));
    let source = format!(" {n} ");

    let spans = highlight_nickel(&source);

    let is_number_detected = spans.iter().any(|span| span.kind == SpanKind::Number);
    assert!(
        is_number_detected,
        "should detect number {n} in spans: {spans:?}"
    );
}
