//! SQL normalizer — preprocesses Seaglass dialect extensions to standard SQL.
//!
//! # FCIS: Functional Core
//!
//! Pure string transformation with no I/O or side effects.
//! Converts Seaglass-specific syntax to standard SQL before
//! handing off to sqlparser.

type NormalizedSql = String;

/// Normalize Seaglass dialect extensions to standard SQL.
///
/// Transformations:
/// - `==` → `=` (outside string literals)
/// - `MATCHES 'pattern'` → `SIMILAR TO 'pattern'`
/// - `IN [...]` → `IN (...)`
/// - Backtick identifiers → double-quoted identifiers
pub fn normalize(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    debug_assert!(result.capacity() >= input.len());
    debug_assert!(len <= input.len());

    while i < len {
        if let Some(new_i) = normalize_string_literal(&chars, i, &mut result) {
            i = new_i;
            continue;
        }

        if let Some(new_i) = normalize_double_equals(&chars, i, &mut result) {
            i = new_i;
            continue;
        }

        if let Some(new_i) = normalize_matches_keyword(&chars, i, &mut result) {
            i = new_i;
            continue;
        }

        if let Some(new_i) = normalize_in_brackets(&chars, i, &mut result) {
            i = new_i;
            continue;
        }

        if let Some(new_i) = normalize_backtick_identifiers(&chars, i, &mut result) {
            i = new_i;
            continue;
        }

        result.push(chars[i]);
        i = i.saturating_add(1);
    }

    result
}

/// Handle string literal normalization, return new index if handled
fn normalize_string_literal(chars: &[char], i: usize, result: &mut NormalizedSql) -> Option<usize> {
    if chars[i] == '\'' {
        result.push('\'');
        let mut i = i.saturating_add(1);
        while i < chars.len() {
            if chars[i] == '\'' {
                let next = i.saturating_add(1);
                if next < chars.len() && chars[next] == '\'' {
                    // Escaped single quote
                    result.push('\'');
                    result.push('\'');
                    i = i.saturating_add(2);
                } else {
                    result.push('\'');
                    i = i.saturating_add(1);
                    break;
                }
            } else {
                result.push(chars[i]);
                i = i.saturating_add(1);
            }
        }
        Some(i)
    } else {
        None
    }
}

/// Handle == → = normalization, return new index if handled
fn normalize_double_equals(chars: &[char], i: usize, result: &mut NormalizedSql) -> Option<usize> {
    if chars[i] == '=' {
        let next = i.saturating_add(1);
        if next >= chars.len() {
            return None; // Let main loop handle single =
        }
        if chars[next] == '=' {
            result.push('=');
            return Some(i.saturating_add(2));
        }
    }
    None
}

/// Handle MATCHES → SIMILAR TO normalization, return new index if handled
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "normalization mutates a heap string through non-const APIs"
    )
)]
fn normalize_matches_keyword(
    chars: &[char],
    i: usize,
    result: &mut NormalizedSql,
) -> Option<usize> {
    let keyword = "MATCHES";
    let keyword_len = keyword.len();
    let keyword_end = i.saturating_add(keyword_len);
    if keyword_end <= chars.len() && matches_keyword(&chars[i..], keyword) {
        // Ensure it's a word boundary before and after
        let is_word_boundary_before = i == 0 || !chars[i.saturating_sub(1)].is_alphanumeric();
        let is_word_boundary_after =
            keyword_end >= chars.len() || !chars[keyword_end].is_alphanumeric();
        if is_word_boundary_before && is_word_boundary_after {
            result.push_str("SIMILAR TO");
            return Some(keyword_end);
        }
    }
    None
}

/// Scan past a quoted string literal, copying characters to result.
/// Returns the new index after the closing quote.
fn scan_string_literal(chars: &[char], start: usize, result: &mut NormalizedSql) -> usize {
    debug_assert!(start <= chars.len());
    debug_assert!(result.len() <= result.capacity());

    let mut i = start;
    for _step in start..chars.len() {
        if i >= chars.len() {
            break;
        }
        if chars[i] == '\'' {
            let next = i.saturating_add(1);
            if next < chars.len() && chars[next] == '\'' {
                result.push('\'');
                result.push('\'');
                i = i.saturating_add(2);
            } else {
                result.push('\'');
                i = i.saturating_add(1);
                break;
            }
        } else {
            result.push(chars[i]);
            i = i.saturating_add(1);
        }
    }
    i
}

/// Copy bracket content replacing `[`/`]` with `(`/`)`, handling string literals.
/// Returns the index after the matching closing bracket.
fn scan_bracket_content(chars: &[char], start: usize, result: &mut NormalizedSql) -> usize {
    debug_assert!(start <= chars.len());
    debug_assert!(result.len() <= result.capacity());

    let mut i = start;
    let mut bracket_depth = 1_u32;
    for _step in start..chars.len() {
        if i >= chars.len() || bracket_depth == 0 {
            break;
        }
        if chars[i] == '\'' {
            result.push('\'');
            i = i.saturating_add(1);
            i = scan_string_literal(chars, i, result);
        } else if chars[i] == '[' {
            bracket_depth = bracket_depth.saturating_add(1);
            result.push('(');
            i = i.saturating_add(1);
        } else if chars[i] == ']' {
            bracket_depth = bracket_depth.saturating_sub(1);
            result.push(')');
            i = i.saturating_add(1);
        } else {
            result.push(chars[i]);
            i = i.saturating_add(1);
        }
    }
    i
}

/// Handle IN [...] → IN (...) normalization, return new index if handled
fn normalize_in_brackets(chars: &[char], i: usize, result: &mut NormalizedSql) -> Option<usize> {
    debug_assert!(i < chars.len());
    debug_assert!(result.len() <= result.capacity());

    let keyword = "IN";
    let keyword_len = keyword.len();
    let keyword_end = i.saturating_add(keyword_len);
    if keyword_end <= chars.len() && matches_keyword(&chars[i..], keyword) {
        let is_word_boundary_before = i == 0 || !chars[i.saturating_sub(1)].is_alphanumeric();
        let is_word_boundary_after =
            keyword_end >= chars.len() || !chars[keyword_end].is_alphanumeric();
        if is_word_boundary_before && is_word_boundary_after {
            // Look ahead past whitespace for '['
            let mut j = keyword_end;
            while j < chars.len() && chars[j].is_whitespace() {
                j = j.saturating_add(1);
            }
            if j < chars.len() && chars[j] == '[' {
                result.push_str("IN");
                // Copy whitespace
                for ch in &chars[keyword_end..j] {
                    result.push(*ch);
                }
                result.push('(');
                let end = scan_bracket_content(chars, j.saturating_add(1), result);
                return Some(end);
            }
        }
    }
    None
}

/// Handle backtick identifier → double-quoted normalization, return new index if handled
fn normalize_backtick_identifiers(
    chars: &[char],
    i: usize,
    result: &mut NormalizedSql,
) -> Option<usize> {
    if chars[i] == '`' {
        result.push('"');
        let mut i = i.saturating_add(1);
        while i < chars.len() && chars[i] != '`' {
            result.push(chars[i]);
            i = i.saturating_add(1);
        }
        result.push('"');
        if i < chars.len() {
            i = i.saturating_add(1); // skip closing backtick
        }
        Some(i)
    } else {
        None
    }
}

/// Case-insensitive keyword match at position.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "case-insensitive iterator comparison is not const on the pinned toolchain"
    )
)]
fn matches_keyword(chars: &[char], keyword: &str) -> bool {
    if chars.len() < keyword.len() {
        return false;
    }
    chars
        .iter()
        .zip(keyword.chars())
        .all(|(c, k)| c.eq_ignore_ascii_case(&k))
}
