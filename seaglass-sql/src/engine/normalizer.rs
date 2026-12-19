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
        if let Some(new_i) = scan_sql_comment(&chars, i) {
            result.extend(chars[i..new_i].iter().copied());
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_string_literal(&chars, i, &mut result) {
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_quoted_identifier(&chars, i, &mut result) {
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

/// Find a comment's end using the pinned sqlparser lexer's line/nesting rules.
/// Unterminated block comments stay unterminated for the parser to reject.
fn scan_sql_comment(chars: &[char], i: usize) -> Option<usize> {
    debug_assert!(i < chars.len());
    let next = chars.get(i.saturating_add(1)).copied();
    if chars[i] == '-' && next == Some('-') {
        return Some(chars[i..].iter().position(|ch| *ch == '\n')
            .map_or(chars.len(), |offset| i.saturating_add(offset)));
    }
    if chars[i] != '/' || next != Some('*') {
        return None;
    }
    let mut j = i.saturating_add(2);
    let mut depth = 1_u32;
    let mut previous = ' ';
    while j < chars.len() {
        let current = chars[j];
        if previous == '/' && current == '*' {
            depth = depth.saturating_add(1);
        } else if previous == '*' && current == '/' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(j.saturating_add(1));
            }
        }
        previous = current;
        j = j.saturating_add(1);
    }
    Some(j)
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

/// Preserve double-quoted SQL identifiers, including doubled embedded quotes.
/// Dialect rewrites must never interpret keywords or operators inside a name.
fn normalize_quoted_identifier(
    chars: &[char],
    i: usize,
    result: &mut NormalizedSql,
) -> Option<usize> {
    if chars[i] != '"' {
        return None;
    }
    result.push('"');
    let mut j = i.saturating_add(1);
    while j < chars.len() {
        result.push(chars[j]);
        if chars[j] == '"' {
            let next = j.saturating_add(1);
            if next < chars.len() && chars[next] == '"' {
                result.push('"');
                j = j.saturating_add(2);
            } else {
                return Some(j.saturating_add(1));
            }
        } else {
            j = j.saturating_add(1);
        }
    }
    Some(j)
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
        let is_word_boundary_before = i == 0 || !is_identifier_part(chars[i.saturating_sub(1)]);
        let is_word_boundary_after =
            keyword_end >= chars.len() || !is_identifier_part(chars[keyword_end]);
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

/// Copy bracket content, preserving comments and quoted text/identifiers.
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
        if let Some(new_i) = scan_sql_comment(chars, i) {
            result.extend(chars[i..new_i].iter().copied());
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_quoted_identifier(chars, i, result) {
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_backtick_identifiers(chars, i, result) {
            i = new_i;
            continue;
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
        let is_word_boundary_before = i == 0 || !is_identifier_part(chars[i.saturating_sub(1)]);
        let is_word_boundary_after =
            keyword_end >= chars.len() || !is_identifier_part(chars[keyword_end]);
        if is_word_boundary_before && is_word_boundary_after {
            // SQL comments can separate IN from the dialect's opening bracket.
            let mut j = keyword_end;
            while j < chars.len() {
                if chars[j].is_whitespace() {
                    j = j.saturating_add(1);
                } else if let Some(new_i) = scan_sql_comment(chars, j) {
                    j = new_i;
                } else {
                    break;
                }
            }
            if j < chars.len() && chars[j] == '[' {
                result.push_str("IN");
                // Copy intervening whitespace and comments verbatim.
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
        while i < chars.len() {
            if chars[i] == '`' {
                let next = i.saturating_add(1);
                if chars.get(next) == Some(&'`') {
                    result.push('`');
                    i = next.saturating_add(1);
                    continue;
                }
                result.push('"');
                return Some(next);
            }
            if chars[i] == '"' {
                result.push('"'); // Escape a literal quote in the target identifier.
            }
            result.push(chars[i]);
            i = i.saturating_add(1);
        }
        // Keep unterminated identifiers unterminated so the parser rejects them.
        Some(i)
    } else {
        None
    }
}

/// Match the identifier lexer used by the expression parser.
fn is_identifier_part(character: char) -> bool {
    sqlparser::dialect::Dialect::is_identifier_part(
        &sqlparser::dialect::GenericDialect {},
        character,
    )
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

/// Rewrite aggregate `FILTER (WHERE cond)` and ordered-set `WITHIN GROUP (ORDER BY x)`
/// clauses, which the pinned sqlparser's generic dialect cannot parse.
/// `PERCENTILE_CONT(p) WITHIN GROUP (ORDER BY x)` becomes `PERCENTILE_CONT(x, p)`
/// (`DESC` reads fraction `1 - p`), `PERCENTILE_DISC(p)` likewise (`DESC` adds a third
/// `TRUE` argument that sorts descending), and
/// `MODE() WITHIN GROUP (ORDER BY x)` becomes `MODE(x)`. `name(args) FILTER (WHERE cond)` becomes
/// `name(CASE WHEN cond THEN first_arg END, other_args)` (keeping `DISTINCT`, and turning
/// `COUNT(*)` into a count of `1`), which aggregates the same rows because aggregates skip
/// NULLs. The text is returned unchanged when it holds no such clause or does not lex.
/// Rewrite DuckDB's `CURRENT_CATALOG` and `CURRENT_CATALOG()` to
/// `CURRENT_DATABASE()` for the full-statement parser. Strings, comments, and
/// quoted identifiers are left alone.
pub fn rewrite_current_catalog(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if let Some(new_i) = scan_sql_comment(&chars, i) {
            result.extend(chars[i..new_i].iter().copied());
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_string_literal(&chars, i, &mut result) {
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_quoted_identifier(&chars, i, &mut result) {
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_current_catalog(&chars, i, &mut result) {
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_current_schema(&chars, i, &mut result) {
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_current_role(&chars, i, &mut result) {
            i = new_i;
            continue;
        }
        if let Some(new_i) = normalize_user_keyword(&chars, i, &mut result) {
            i = new_i;
            continue;
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

fn normalize_current_catalog(chars: &[char], i: usize, result: &mut String) -> Option<usize> {
    const KEYWORD: &str = "CURRENT_CATALOG";
    let end = i.checked_add(KEYWORD.len())?;
    if end > chars.len()
        || !chars[i..end]
            .iter()
            .zip(KEYWORD.chars())
            .all(|(actual, expected)| actual.eq_ignore_ascii_case(&expected))
    {
        return None;
    }
    let identifier = |character: char| character.is_alphanumeric() || character == '_';
    if i > 0 && identifier(chars[i - 1]) || end < chars.len() && identifier(chars[end]) {
        return None;
    }
    let mut next = end;
    while next < chars.len() && chars[next].is_whitespace() {
        next += 1;
    }
    if next < chars.len() && chars[next] == '(' {
        next += 1;
        while next < chars.len() && chars[next].is_whitespace() {
            next += 1;
        }
        if next < chars.len() && chars[next] == ')' {
            next += 1;
        }
    }
    result.push_str("CURRENT_DATABASE()");
    Some(next)
}

fn normalize_current_schema(chars: &[char], i: usize, result: &mut String) -> Option<usize> {
    const KEYWORD: &str = "CURRENT_SCHEMA";
    let end = i.checked_add(KEYWORD.len())?;
    if end > chars.len()
        || !chars[i..end]
            .iter()
            .zip(KEYWORD.chars())
            .all(|(actual, expected)| actual.eq_ignore_ascii_case(&expected))
    {
        return None;
    }
    let identifier = |character: char| character.is_alphanumeric() || character == '_';
    if i > 0 && identifier(chars[i - 1]) || end < chars.len() && identifier(chars[end]) {
        return None;
    }
    let mut next = end;
    while next < chars.len() && chars[next].is_whitespace() {
        next += 1;
    }
    if next < chars.len() && chars[next] == '(' {
        next += 1;
        while next < chars.len() && chars[next].is_whitespace() {
            next += 1;
        }
        if next < chars.len() && chars[next] == ')' {
            next += 1;
        }
    }
    result.push_str("CURRENT_SCHEMA()");
    Some(next)
}

fn normalize_current_role(chars: &[char], i: usize, result: &mut String) -> Option<usize> {
    const KEYWORD: &str = "CURRENT_ROLE";
    let end = i.checked_add(KEYWORD.len())?;
    if end > chars.len()
        || !chars[i..end]
            .iter()
            .zip(KEYWORD.chars())
            .all(|(actual, expected)| actual.eq_ignore_ascii_case(&expected))
    {
        return None;
    }
    let identifier = |character: char| character.is_alphanumeric() || character == '_';
    if i > 0 && identifier(chars[i - 1]) || end < chars.len() && identifier(chars[end]) {
        return None;
    }
    let mut next = end;
    while next < chars.len() && chars[next].is_whitespace() {
        next += 1;
    }
    if next < chars.len() && chars[next] == '(' {
        next += 1;
        while next < chars.len() && chars[next].is_whitespace() {
            next += 1;
        }
        if next < chars.len() && chars[next] == ')' {
            next += 1;
        }
    }
    result.push_str("'duckdb'");
    Some(next)
}

fn normalize_user_keyword(chars: &[char], i: usize, result: &mut String) -> Option<usize> {
    for keyword in ["CURRENT_USER", "SESSION_USER", "CURRENT_ROLE", "USER"] {
        let end = i.checked_add(keyword.len())?;
        if end > chars.len()
            || !chars[i..end]
                .iter()
                .zip(keyword.chars())
                .all(|(actual, expected)| actual.eq_ignore_ascii_case(&expected))
        {
            continue;
        }
        let identifier = |character: char| character.is_alphanumeric() || character == '_';
        if i > 0 && identifier(chars[i - 1]) || end < chars.len() && identifier(chars[end]) {
            continue;
        }
        let mut next = end;
        while next < chars.len() && chars[next].is_whitespace() {
            next += 1;
        }
        if next < chars.len() && chars[next] == '(' {
            next += 1;
            while next < chars.len() && chars[next].is_whitespace() {
                next += 1;
            }
            if next < chars.len() && chars[next] == ')' {
                next += 1;
            }
        }
        result.push_str("'duckdb'");
        return Some(next);
    }
    None
}

pub fn rewrite_aggregate_filters(sql: &str) -> std::borrow::Cow<'_, str> {
    use sqlparser::tokenizer::{Token, Tokenizer};
    let dialect = sqlparser::dialect::GenericDialect {};
    let Ok(mut tokens) = Tokenizer::new(&dialect, sql).tokenize() else {
        return std::borrow::Cow::Borrowed(sql);
    };
    let mut changed = false;
    // Each rewrite removes one FILTER; the bound stops a malformed clause from looping.
    for _ in 0..tokens.len() {
        let next = rewrite_first_aggregate_filter(&tokens)
            .or_else(|| rewrite_first_listagg(&tokens))
            .or_else(|| rename_first_aggregate_alias(&tokens))
            .or_else(|| qualify_first_semi_join(&tokens))
            .or_else(|| mark_first_quantified_subquery(&tokens))
            .or_else(|| rewrite_first_div_operator(&tokens))
            .or_else(|| rewrite_first_bitwise_not(&tokens))
            .or_else(|| rewrite_first_between_symmetric(&tokens))
            .or_else(|| rewrite_first_within_group(&tokens))
            .or_else(|| expand_first_window_inheritance(&tokens))
            .or_else(|| rename_windowed_array_agg(&tokens))
            .or_else(|| rewrite_first_trim_side_without_characters(&tokens))
            .or_else(|| rewrite_first_glob(&tokens))
            .or_else(|| drop_first_materialized_hint(&tokens));
        match next {
            Some(next) => {
                tokens = next;
                changed = true;
            }
            None => break,
        }
    }
    if !changed {
        return std::borrow::Cow::Borrowed(sql);
    }
    std::borrow::Cow::Owned(tokens.iter().map(Token::to_string).collect())
}

fn is_keyword(token: &sqlparser::tokenizer::Token, keyword: &str) -> bool {
    matches!(token, sqlparser::tokenizer::Token::Word(word)
        if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(keyword))
}

fn is_blank(token: &sqlparser::tokenizer::Token) -> bool {
    matches!(token, sqlparser::tokenizer::Token::Whitespace(_))
}

/// The index of the next non-whitespace token at or after `from`.
fn next_solid(tokens: &[sqlparser::tokenizer::Token], from: usize) -> Option<usize> {
    (from..tokens.len()).find(|&index| !is_blank(&tokens[index]))
}

/// The index of the `)` matching the `(` at `open`.
fn matching_paren(tokens: &[sqlparser::tokenizer::Token], open: usize) -> Option<usize> {
    use sqlparser::tokenizer::Token;
    let mut depth = 0_usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        match token {
            Token::LParen => depth = depth.saturating_add(1),
            Token::RParen => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// The index of the `(` matching the `)` at `close`.
fn opening_paren(tokens: &[sqlparser::tokenizer::Token], close: usize) -> Option<usize> {
    use sqlparser::tokenizer::Token;
    let mut depth = 0_usize;
    for index in (0..=close).rev() {
        match tokens[index] {
            Token::RParen => depth = depth.saturating_add(1),
            Token::LParen => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn rewrite_first_aggregate_filter(
    tokens: &[sqlparser::tokenizer::Token],
) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};
    for (filter_at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "FILTER") {
            continue;
        }
        // `name ( args ) FILTER ( WHERE cond )`
        let call_close = (0..filter_at).rev().find(|&index| !is_blank(&tokens[index]))?;
        if tokens[call_close] != Token::RParen {
            continue;
        }
        let Some(filter_open) = next_solid(tokens, filter_at + 1).filter(|&index| tokens[index] == Token::LParen) else {
            continue;
        };
        let Some(where_at) = next_solid(tokens, filter_open + 1).filter(|&index| is_keyword(&tokens[index], "WHERE")) else {
            continue;
        };
        let filter_close = matching_paren(tokens, filter_open)?;
        let call_open = opening_paren(tokens, call_close)?;
        // ARRAY_AGG/LIST keep NULL elements, so the generic `CASE WHEN cond THEN arg END`
        // rewrite would turn a filtered-out row into a NULL element. Their FILTER becomes
        // an internal call whose first argument is the condition; the translator filters
        // the input rows before aggregating (Polars `Expr::filter`).
        let name_at = (0..call_open).rev().find(|&index| !is_blank(&tokens[index]));
        if let Some(name_at) = name_at {
            if let Token::Word(word) = &tokens[name_at] {
                if word.value.eq_ignore_ascii_case("ARRAY_AGG")
                    || word.value.eq_ignore_ascii_case("LIST")
                {
                    let space = Token::Whitespace(Whitespace::Space);
                    let mut rewritten = tokens[..name_at].to_vec();
                    rewritten.push(Token::make_word("SEAGLASS_LIST_FILTER", None));
                    rewritten.extend_from_slice(&tokens[name_at + 1..=call_open]);
                    let mut args_start = call_open + 1;
                    if let Some(first) = next_solid(tokens, call_open + 1) {
                        if first < call_close && is_keyword(&tokens[first], "DISTINCT") {
                            rewritten.extend_from_slice(&tokens[call_open + 1..=first]);
                            rewritten.push(space.clone());
                            args_start = first + 1;
                        }
                    }
                    rewritten.extend_from_slice(&tokens[where_at + 1..filter_close]);
                    rewritten.push(Token::Comma);
                    rewritten.push(space);
                    rewritten.extend_from_slice(&tokens[args_start..=call_close]);
                    rewritten.extend_from_slice(&tokens[filter_close + 1..]);
                    return Some(rewritten);
                }
            }
        }
        // First argument: up to the first comma outside nested parentheses.
        let mut depth = 0_usize;
        let mut first_end = call_close;
        for (index, token) in tokens.iter().enumerate().take(call_close).skip(call_open + 1) {
            match token {
                Token::LParen => depth = depth.saturating_add(1),
                Token::RParen => depth = depth.saturating_sub(1),
                Token::Comma if depth == 0 => {
                    first_end = index;
                    break;
                }
                _ => {}
            }
        }
        let mut first_start = next_solid(tokens, call_open + 1)?;
        let mut rewritten: Vec<Token> = tokens[..=call_open].to_vec();
        if first_start < first_end && is_keyword(&tokens[first_start], "DISTINCT") {
            rewritten.extend_from_slice(&tokens[call_open + 1..=first_start]);
            rewritten.push(Token::Whitespace(Whitespace::Space));
            first_start += 1;
        }
        let argument: Vec<Token> = tokens[first_start..first_end].to_vec();
        let is_star = argument.iter().filter(|token| !is_blank(token)).eq([&Token::Mul]);
        let word = |text: &str| Token::make_keyword(text);
        let space = Token::Whitespace(Whitespace::Space);
        rewritten.extend([word("CASE"), space.clone(), word("WHEN"), space.clone(), Token::LParen]);
        rewritten.extend_from_slice(&tokens[where_at + 1..filter_close]);
        rewritten.extend([Token::RParen, space.clone(), word("THEN"), space.clone(), Token::LParen]);
        if is_star {
            rewritten.push(Token::Number("1".to_string(), false));
        } else {
            rewritten.extend(argument);
        }
        rewritten.extend([Token::RParen, space.clone(), word("END")]);
        rewritten.extend_from_slice(&tokens[first_end..=call_close]);
        rewritten.extend_from_slice(&tokens[filter_close + 1..]);
        return Some(rewritten);
    }
    None
}

/// Merge a named window that inherits another (`WINDOW w AS (PARTITION BY g), w2 AS (w
/// ORDER BY k)`) into a self-contained spec. sqlparser 0.39's `WindowSpec` has no
/// window-name field, so the inheritance cannot reach the AST; expanding the text first
/// keeps the SQL-standard form working. Chains resolve recursively; a cycle is left for
/// the parser to reject.
fn expand_first_window_inheritance(
    tokens: &[sqlparser::tokenizer::Token],
) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};

    fn resolve(
        index: usize,
        definitions: &[(usize, usize, String)],
        tokens: &[Token],
        stack: &mut Vec<usize>,
    ) -> Option<Vec<Token>> {
        if stack.contains(&index) {
            return None;
        }
        stack.push(index);
        let (open, close, _) = &definitions[index];
        let inner = tokens[open + 1..*close].to_vec();
        let Some(first) = next_solid(&inner, 0) else {
            stack.pop();
            return Some(inner);
        };
        let Token::Word(word) = &inner[first] else {
            stack.pop();
            return Some(inner);
        };
        let base = definitions
            .iter()
            .position(|(_, _, name)| name.eq_ignore_ascii_case(&word.value))
            .filter(|base| *base != index);
        let Some(base) = base else {
            stack.pop();
            return Some(inner);
        };
        let base_tokens = resolve(base, definitions, tokens, stack);
        stack.pop();
        let mut resolved = base_tokens?;
        let rest = &inner[first + 1..];
        if rest.iter().any(|token| !is_blank(token)) {
            resolved.push(Token::Whitespace(Whitespace::Space));
            resolved.extend_from_slice(rest);
        }
        Some(resolved)
    }

    for window_at in 0..tokens.len() {
        if !is_keyword(&tokens[window_at], "WINDOW") {
            continue;
        }
        let mut definitions: Vec<(usize, usize, String)> = Vec::new();
        let mut cursor = window_at + 1;
        while let Some(name_at) = next_solid(tokens, cursor) {
            let Token::Word(name) = &tokens[name_at] else { break };
            let Some(as_at) = next_solid(tokens, name_at + 1) else { break };
            if !is_keyword(&tokens[as_at], "AS") {
                break;
            }
            let Some(open) = next_solid(tokens, as_at + 1) else { break };
            if tokens[open] != Token::LParen {
                break;
            }
            let close = matching_paren(tokens, open)?;
            definitions.push((open, close, name.value.to_ascii_lowercase()));
            match next_solid(tokens, close + 1) {
                Some(comma) if tokens[comma] == Token::Comma => cursor = comma + 1,
                _ => break,
            }
        }
        if definitions.len() < 2 {
            continue;
        }
        let resolved: Vec<Vec<Token>> = (0..definitions.len())
            .map(|index| resolve(index, &definitions, tokens, &mut Vec::new()))
            .collect::<Option<Vec<_>>>()?;
        let changed = definitions
            .iter()
            .enumerate()
            .any(|(index, (open, close, _))| {
                let original: Vec<&Token> =
                    tokens[open + 1..*close].iter().filter(|token| !is_blank(token)).collect();
                let expanded: Vec<&Token> =
                    resolved[index].iter().filter(|token| !is_blank(token)).collect();
                original != expanded
            });
        if !changed {
            continue;
        }
        let mut rewritten = Vec::with_capacity(tokens.len());
        let mut cursor = 0;
        for (index, (open, close, _)) in definitions.iter().enumerate() {
            rewritten.extend_from_slice(&tokens[cursor..=*open]);
            rewritten.extend_from_slice(&resolved[index]);
            cursor = *close;
        }
        rewritten.extend_from_slice(&tokens[cursor..]);
        return Some(rewritten);
    }
    None
}

fn rewrite_first_within_group(
    tokens: &[sqlparser::tokenizer::Token],
) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};
    for (within_at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "WITHIN") {
            continue;
        }
        // `name ( [p] ) WITHIN GROUP ( ORDER BY x [ASC | DESC] )`
        let Some(group_at) = next_solid(tokens, within_at + 1).filter(|&index| is_keyword(&tokens[index], "GROUP")) else {
            continue;
        };
        let Some(open) = next_solid(tokens, group_at + 1).filter(|&index| tokens[index] == Token::LParen) else {
            continue;
        };
        let Some(order_at) = next_solid(tokens, open + 1).filter(|&index| is_keyword(&tokens[index], "ORDER")) else {
            continue;
        };
        let Some(by_at) = next_solid(tokens, order_at + 1).filter(|&index| is_keyword(&tokens[index], "BY")) else {
            continue;
        };
        let close = matching_paren(tokens, open)?;
        let call_close = (0..within_at).rev().find(|&index| !is_blank(&tokens[index]))?;
        if tokens[call_close] != Token::RParen {
            continue;
        }
        let call_open = opening_paren(tokens, call_close)?;
        let name_at = (0..call_open).rev().find(|&index| !is_blank(&tokens[index]))?;
        let Token::Word(name) = &tokens[name_at] else { continue };
        let function = name.value.to_uppercase();
        // The ordering key, without a trailing ASC/DESC.
        let mut key_end = close;
        let last = (by_at + 1..close).rev().find(|&index| !is_blank(&tokens[index]))?;
        let descending = is_keyword(&tokens[last], "DESC");
        if descending || is_keyword(&tokens[last], "ASC") {
            key_end = last;
        }
        let key = &tokens[by_at + 1..key_end];
        let fraction = &tokens[call_open + 1..call_close];
        let space = Token::Whitespace(Whitespace::Space);
        let mut arguments: Vec<Token> = Vec::with_capacity(key.len() + fraction.len() + 8);
        arguments.push(Token::LParen);
        arguments.extend_from_slice(key);
        arguments.push(Token::RParen);
        match function.as_str() {
            "MODE" => {}
            "PERCENTILE_CONT" | "PERCENTILE_DISC" => {
                arguments.extend([Token::Comma, space.clone()]);
                if descending && function == "PERCENTILE_CONT" {
                    arguments.extend([Token::Number("1".to_string(), false), space.clone(), Token::Minus, space.clone()]);
                }
                arguments.push(Token::LParen);
                arguments.extend_from_slice(fraction);
                arguments.push(Token::RParen);
                if descending && function == "PERCENTILE_DISC" {
                    // A third TRUE argument reads the values in descending order.
                    arguments.extend([Token::Comma, space.clone(), Token::make_keyword("TRUE")]);
                }
            }
            _ => continue,
        }
        let mut rewritten: Vec<Token> = tokens[..=call_open].to_vec();
        rewritten.extend(arguments);
        rewritten.push(Token::RParen);
        rewritten.extend_from_slice(&tokens[close + 1..]);
        return Some(rewritten);
    }
    None
}

/// Whether `token` can end an operand, so that an operator may follow it. Keywords
/// that open or join clauses cannot; any other word can, because names such as
/// `day`, `div`, or `NULL` lex as keywords.
fn ends_operand(token: &sqlparser::tokenizer::Token) -> bool {
    use sqlparser::tokenizer::Token;
    const NOT_OPERANDS: [&str; 22] = [
        "SELECT", "DISTINCT", "WHERE", "AND", "OR", "NOT", "ON", "BY", "WHEN", "THEN", "ELSE", "CASE", "BETWEEN",
        "IN", "IS", "LIKE", "AS", "FROM", "JOIN", "HAVING", "RETURN", "OVER",
    ];
    match token {
        Token::Number(..) | Token::RParen | Token::SingleQuotedString(_) => true,
        Token::Word(word) => word.quote_style.is_some() || !NOT_OPERANDS.iter().any(|keyword| is_keyword(token, keyword)),
        _ => false,
    }
}

/// MySQL `a DIV b` is integer division; the generic dialect cannot parse it. Spell it
/// `a // b`. `DIV` counts as the operator only between two operands, so a column
/// named `div` still reads as a name.
/// `TRIM(LEADING FROM x)` (no character set) as `LTRIM(x)`; TRAILING is `RTRIM`, BOTH
/// `TRIM`. The generic parser needs characters before FROM.
fn rewrite_first_trim_side_without_characters(
    tokens: &[sqlparser::tokenizer::Token],
) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};
    for (at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "TRIM") {
            continue;
        }
        let Some(open) = next_solid(tokens, at + 1) else { continue };
        if tokens[open] != Token::LParen {
            continue;
        }
        let Some(side) = next_solid(tokens, open + 1) else { continue };
        let function = if is_keyword(&tokens[side], "LEADING") {
            "LTRIM"
        } else if is_keyword(&tokens[side], "TRAILING") {
            "RTRIM"
        } else if is_keyword(&tokens[side], "BOTH") {
            "TRIM"
        } else {
            continue;
        };
        let Some(from) = next_solid(tokens, side + 1) else { continue };
        if !is_keyword(&tokens[from], "FROM") {
            continue;
        }
        let mut rewritten = tokens.to_vec();
        rewritten[at] = Token::make_word(function, None);
        rewritten[side] = Token::Whitespace(Whitespace::Space);
        rewritten[from] = Token::Whitespace(Whitespace::Space);
        return Some(rewritten);
    }
    None
}

/// `WITH t AS [NOT] MATERIALIZED (...)`: a planner hint (PostgreSQL, DuckDB) the parser does
/// not accept. Every CTE is planned once here, so the hint is dropped.
fn drop_first_materialized_hint(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};
    for (at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "AS") {
            continue;
        }
        let Some(mut hint) = next_solid(tokens, at + 1) else { continue };
        let mut words = vec![hint];
        if is_keyword(&tokens[hint], "NOT") {
            let Some(next) = next_solid(tokens, hint + 1) else { continue };
            hint = next;
            words.push(hint);
        }
        if !is_keyword(&tokens[hint], "MATERIALIZED") {
            continue;
        }
        let Some(open) = next_solid(tokens, hint + 1) else { continue };
        if tokens[open] != Token::LParen {
            continue;
        }
        let mut rewritten = tokens.to_vec();
        for word in words {
            rewritten[word] = Token::Whitespace(Whitespace::Space);
        }
        return Some(rewritten);
    }
    None
}

/// `x [NOT] GLOB 'pattern'` as `x [NOT] REGEXP '^...$'`: `*` is any text, `?` one
/// character, `[...]` a class (`[!...]` negated), everything else literal. The pattern
/// must be a string literal.
fn rewrite_first_glob(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::Token;
    for (at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "GLOB") {
            continue;
        }
        let Some(pattern) = next_solid(tokens, at + 1) else { continue };
        let Token::SingleQuotedString(glob) = &tokens[pattern] else { continue };
        let mut rewritten = tokens.to_vec();
        rewritten[at] = Token::make_word("REGEXP", None);
        rewritten[pattern] = Token::SingleQuotedString(glob_to_regex(glob));
        return Some(rewritten);
    }
    None
}

/// Pure: a GLOB pattern as an anchored regex.
fn glob_to_regex(glob: &str) -> String {
    let mut regex = String::from("^(?s:");
    let mut chars = glob.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '*' => regex.push_str(".*"),
            '?' => regex.push('.'),
            '[' => {
                // A class runs to the next `]` (a leading `]` is literal); unclosed is literal.
                let rest: String = chars.clone().collect();
                let body_start = usize::from(rest.starts_with('!')) + usize::from(rest[usize::from(rest.starts_with('!'))..].starts_with(']'));
                match rest[body_start..].find(']').map(|end| end + body_start) {
                    Some(end) => {
                        let negated = rest.starts_with('!');
                        let body = &rest[usize::from(negated)..end];
                        regex.push('[');
                        if negated {
                            regex.push('^');
                        }
                        for member in body.chars() {
                            if matches!(member, '\\' | '[' | ']' | '^') {
                                regex.push('\\');
                            }
                            regex.push(member);
                        }
                        regex.push(']');
                        for _ in 0..=end {
                            chars.next();
                        }
                    }
                    None => regex.push_str("\\["),
                }
            }
            other => regex.push_str(&regex::escape(&other.to_string())),
        }
    }
    regex.push_str(")$");
    regex
}

fn rewrite_first_div_operator(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::Token;
    let operand_end = ends_operand;
    for (at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "DIV") {
            continue;
        }
        let Some(before) = (0..at).rev().find(|&index| !is_blank(&tokens[index])) else { continue };
        let Some(after) = next_solid(tokens, at + 1) else { continue };
        if !operand_end(&tokens[before]) || matches!(tokens[after], Token::Comma | Token::RParen | Token::EOF) {
            continue;
        }
        let mut rewritten = tokens.to_vec();
        rewritten[at] = Token::DuckIntDiv;
        return Some(rewritten);
    }
    None
}

/// Prefix `~x` (bitwise NOT) is `-1 - x` for two's-complement integers; the generic
/// dialect cannot parse it. The operand is the next atom: a number, a (qualified)
/// name with an optional call, or a parenthesized group. Infix `~` (regex match)
/// follows an operand and is left alone.
fn rewrite_first_bitwise_not(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};
    for (at, token) in tokens.iter().enumerate() {
        if *token != Token::Tilde {
            continue;
        }
        let before = (0..at).rev().find(|&index| !is_blank(&tokens[index]));
        let infix = before.is_some_and(|index| ends_operand(&tokens[index]));
        if infix {
            continue;
        }
        let start = next_solid(tokens, at + 1)?;
        let end = match &tokens[start] {
            Token::LParen => matching_paren(tokens, start)?,
            Token::Number(..) => start,
            Token::Word(_) => {
                let mut end = start;
                // `a.b.c`
                while tokens.get(end + 1) == Some(&Token::Period)
                    && matches!(tokens.get(end + 2), Some(Token::Word(_)))
                {
                    end += 2;
                }
                // `f(...)`
                if let Some(open) = next_solid(tokens, end + 1).filter(|&index| tokens[index] == Token::LParen) {
                    end = matching_paren(tokens, open)?;
                }
                end
            }
            _ => continue,
        };
        let space = Token::Whitespace(Whitespace::Space);
        let mut rewritten: Vec<Token> = tokens[..at].to_vec();
        rewritten.extend([
            Token::LParen,
            Token::Minus,
            Token::Number("1".to_string(), false),
            space.clone(),
            Token::Minus,
            space,
            Token::LParen,
        ]);
        rewritten.extend_from_slice(&tokens[start..=end]);
        rewritten.extend([Token::RParen, Token::RParen]);
        rewritten.extend_from_slice(&tokens[end + 1..]);
        return Some(rewritten);
    }
    None
}

/// `x BETWEEN SYMMETRIC a AND b` accepts the bounds in either order. Rewrite the bounds
/// to `CASE` expressions that put the smaller first, and that are NULL when either
/// bound is NULL, which is what PostgreSQL's
/// `x BETWEEN a AND b OR x BETWEEN b AND a` yields then.
fn rewrite_first_between_symmetric(
    tokens: &[sqlparser::tokenizer::Token],
) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};
    const ENDS: [&str; 15] = [
        "AND", "OR", "THEN", "WHEN", "ELSE", "END", "FROM", "WHERE", "GROUP", "HAVING", "ORDER", "LIMIT", "AS",
        "UNION", "OFFSET",
    ];
    for (between_at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "BETWEEN") {
            continue;
        }
        let Some(symmetric_at) = next_solid(tokens, between_at + 1).filter(|&index| is_keyword(&tokens[index], "SYMMETRIC")) else {
            continue;
        };
        // A bound runs to the first depth-0 terminator.
        let bound_end = |from: usize| {
            let mut depth = 0_usize;
            for (index, token) in tokens.iter().enumerate().skip(from) {
                match token {
                    Token::LParen => depth = depth.saturating_add(1),
                    Token::RParen if depth == 0 => return index,
                    Token::RParen => depth -= 1,
                    Token::Comma | Token::SemiColon | Token::EOF if depth == 0 => return index,
                    Token::Word(_) if depth == 0 && ENDS.iter().any(|end| is_keyword(token, end)) => return index,
                    _ => {}
                }
            }
            tokens.len()
        };
        let low_end = bound_end(symmetric_at + 1);
        if !tokens.get(low_end).is_some_and(|token| is_keyword(token, "AND")) {
            continue;
        }
        let high_end = bound_end(low_end + 1);
        let low = &tokens[symmetric_at + 1..low_end];
        let high = &tokens[low_end + 1..high_end];
        if low.iter().all(is_blank) || high.iter().all(is_blank) {
            continue;
        }
        let space = Token::Whitespace(Whitespace::Space);
        let word = |text: &str| Token::make_keyword(text);
        let group = |out: &mut Vec<Token>, part: &[Token]| {
            out.push(Token::LParen);
            out.extend_from_slice(part);
            out.push(Token::RParen);
        };
        // CASE WHEN low IS NULL OR high IS NULL THEN NULL WHEN low <= high THEN first ELSE second END
        let ordered = |out: &mut Vec<Token>, first: &[Token], second: &[Token]| {
            out.extend([word("CASE"), space.clone(), word("WHEN"), space.clone()]);
            group(out, low);
            out.extend([space.clone(), word("IS"), space.clone(), word("NULL"), space.clone(), word("OR"), space.clone()]);
            group(out, high);
            out.extend([space.clone(), word("IS"), space.clone(), word("NULL"), space.clone(), word("THEN"), space.clone(), word("NULL"), space.clone(), word("WHEN"), space.clone()]);
            group(out, low);
            out.extend([space.clone(), Token::LtEq, space.clone()]);
            group(out, high);
            out.extend([space.clone(), word("THEN"), space.clone()]);
            group(out, first);
            out.extend([space.clone(), word("ELSE"), space.clone()]);
            group(out, second);
            out.extend([space.clone(), word("END"), space.clone()]);
        };
        let mut rewritten: Vec<Token> = tokens[..=between_at].to_vec();
        rewritten.push(space.clone());
        ordered(&mut rewritten, low, high);
        rewritten.extend([word("AND"), space.clone()]);
        ordered(&mut rewritten, high, low);
        rewritten.extend_from_slice(&tokens[high_end..]);
        return Some(rewritten);
    }
    None
}

/// `x op ANY|SOME|ALL (SELECT ...)`: the parser cannot read the quantifier, so spell it
/// as a marker call around the subquery (`x op __SEAGLASS_ANY__((SELECT ...))`); the
/// planner expands it (`crate::quantified`).
fn mark_first_quantified_subquery(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::Token;
    for (at, token) in tokens.iter().enumerate() {
        let marker = if is_keyword(token, "ANY") || is_keyword(token, "SOME") {
            crate::quantified::ANY_MARKER
        } else if is_keyword(token, "ALL") {
            crate::quantified::ALL_MARKER
        } else {
            continue;
        };
        let Some(before) = (0..at).rev().find(|&index| !is_blank(&tokens[index])) else { continue };
        if !matches!(tokens[before], Token::Eq | Token::Neq | Token::Lt | Token::Gt | Token::LtEq | Token::GtEq) {
            continue;
        }
        let Some(open) = next_solid(tokens, at + 1).filter(|&index| tokens[index] == Token::LParen) else { continue };
        if !next_solid(tokens, open + 1).is_some_and(|index| is_keyword(&tokens[index], "SELECT") || is_keyword(&tokens[index], "WITH")) {
            continue;
        }
        let close = matching_paren(tokens, open)?;
        let mut rewritten = tokens[..at].to_vec();
        rewritten.push(Token::make_word(marker, None));
        rewritten.push(Token::LParen);
        rewritten.extend_from_slice(&tokens[open..=close]);
        rewritten.push(Token::RParen);
        rewritten.extend_from_slice(&tokens[close + 1..]);
        return Some(rewritten);
    }
    None
}

/// DuckDB writes `a SEMI JOIN b` / `a ANTI JOIN b`; the parser reads a bare `SEMI` as an
/// alias of `a`. Spell them `LEFT SEMI JOIN` / `LEFT ANTI JOIN`.
fn qualify_first_semi_join(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};
    for (at, token) in tokens.iter().enumerate() {
        if !(is_keyword(token, "SEMI") || is_keyword(token, "ANTI")) {
            continue;
        }
        if !next_solid(tokens, at + 1).is_some_and(|index| is_keyword(&tokens[index], "JOIN")) {
            continue;
        }
        let before = (0..at).rev().find(|&index| !is_blank(&tokens[index]));
        if before.is_some_and(|index| is_keyword(&tokens[index], "LEFT") || is_keyword(&tokens[index], "RIGHT")) {
            continue;
        }
        let mut rewritten = tokens[..at].to_vec();
        rewritten.extend([Token::make_keyword("LEFT"), Token::Whitespace(Whitespace::Space)]);
        rewritten.extend_from_slice(&tokens[at..]);
        return Some(rewritten);
    }
    None
}

/// Aggregate names other engines use for ones this engine already has: DuckDB's
/// `QUANTILE_CONT(x, p)` / `QUANTILE_DISC(x, p)` and standard `COVAR_SAMP(a, b)`.
const AGGREGATE_ALIASES: [(&str, &str); 3] =
    [("QUANTILE_CONT", "PERCENTILE_CONT"), ("QUANTILE_DISC", "PERCENTILE_DISC"), ("COVAR_SAMP", "COVAR")];

/// Rename the first call to an aggregate alias (`name (`) to the engine's own name.
fn rename_first_aggregate_alias(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::Token;
    for (at, token) in tokens.iter().enumerate() {
        let Some((_, canonical)) = AGGREGATE_ALIASES.iter().find(|(alias, _)| is_keyword(token, alias)) else {
            continue;
        };
        if next_solid(tokens, at + 1).is_some_and(|index| tokens[index] == Token::LParen) {
            let mut renamed = tokens.to_vec();
            renamed[at] = Token::make_word(canonical, None);
            return Some(renamed);
        }
    }
    None
}

/// sqlparser reads `LISTAGG` as its own expression, which the planner does not
/// evaluate. `LISTAGG(x [, sep]) [WITHIN GROUP (ORDER BY ...)]` becomes
/// `STRING_AGG(x, sep [ORDER BY ...])`; the separator defaults to `''`, as in
/// Oracle and Snowflake.
fn rewrite_first_listagg(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::{Token, Whitespace};
    for (name_at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "LISTAGG") {
            continue;
        }
        let Some(open) = next_solid(tokens, name_at + 1).filter(|&index| tokens[index] == Token::LParen) else {
            continue;
        };
        let close = matching_paren(tokens, open)?;
        let mut depth = 0_usize;
        let has_separator = tokens[open + 1..close].iter().any(|token| match token {
            Token::LParen => {
                depth = depth.saturating_add(1);
                false
            }
            Token::RParen => {
                depth = depth.saturating_sub(1);
                false
            }
            Token::Comma => depth == 0,
            _ => false,
        });
        // An optional `WITHIN GROUP ( ORDER BY ... )` after the call.
        let within = next_solid(tokens, close + 1)
            .filter(|&index| is_keyword(&tokens[index], "WITHIN"))
            .and_then(|within_at| {
                let group_at = next_solid(tokens, within_at + 1).filter(|&index| is_keyword(&tokens[index], "GROUP"))?;
                let group_open = next_solid(tokens, group_at + 1).filter(|&index| tokens[index] == Token::LParen)?;
                next_solid(tokens, group_open + 1).filter(|&index| is_keyword(&tokens[index], "ORDER"))?;
                Some((group_open, matching_paren(tokens, group_open)?))
            });
        let space = Token::Whitespace(Whitespace::Space);
        let mut rewritten: Vec<Token> = tokens[..name_at].to_vec();
        rewritten.push(Token::make_word("STRING_AGG", None));
        rewritten.extend_from_slice(&tokens[name_at + 1..close]);
        if !has_separator {
            rewritten.extend([Token::Comma, space.clone(), Token::SingleQuotedString(String::new())]);
        }
        let rest = match within {
            Some((group_open, group_close)) => {
                rewritten.push(space);
                rewritten.extend_from_slice(&tokens[group_open + 1..group_close]);
                group_close + 1
            }
            None => close + 1,
        };
        rewritten.push(Token::RParen);
        rewritten.extend_from_slice(&tokens[rest..]);
        return Some(rewritten);
    }
    None
}

/// sqlparser reads `ARRAY_AGG(...)` as a special expression with no `OVER`; spell a
/// windowed call `LIST(...)`, an ordinary function the translator treats the same way.
fn rename_windowed_array_agg(tokens: &[sqlparser::tokenizer::Token]) -> Option<Vec<sqlparser::tokenizer::Token>> {
    use sqlparser::tokenizer::Token;
    for (name_at, token) in tokens.iter().enumerate() {
        if !is_keyword(token, "ARRAY_AGG") {
            continue;
        }
        let Some(open) = next_solid(tokens, name_at + 1).filter(|&index| tokens[index] == Token::LParen) else {
            continue;
        };
        let close = matching_paren(tokens, open)?;
        if next_solid(tokens, close + 1).is_some_and(|index| is_keyword(&tokens[index], "OVER")) {
            let mut renamed = tokens.to_vec();
            renamed[name_at] = Token::make_word("LIST", None);
            return Some(renamed);
        }
    }
    None
}
