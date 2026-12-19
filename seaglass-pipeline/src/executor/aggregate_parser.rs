//! Aggregate expression parser for validation rules.
//!
//! Parses Seaglass-specific aggregate validation syntax into a structured AST.
//! The syntax is intentionally constrained (not standard SQL):
//!
//! ```text
//! AGG(col) GROUP BY col1, col2 OP AGG(col) GROUP BY col1, col2
//! AGG(col) GROUP BY col1, col2 OP literal
//! AGG(col) GROUP BY col1, col2
//! ```

use crate::executor::ExecutorError;
use polars::prelude::*;

/// Maximum GROUP BY columns allowed.
const MAX_GROUP_BY_COLUMNS: usize = 32;

/// Initial token buffer capacity for aggregate expression parsing.
const INITIAL_TOKEN_CAPACITY_ITEMS: usize = 32;

/// Maximum aggregate expression size accepted by the parser.
const MAX_AGGREGATE_EXPRESSION_BYTES: usize = 10_000;

/// Delta degrees of freedom of the sample statistics (`STDDEV`, `VARIANCE`).
const SAMPLE_DDOF: u8 = 1;

/// Delta degrees of freedom of the population statistics (`STDDEV_POP`, `VAR_POP`).
const POPULATION_DDOF: u8 = 0;

/// Aggregate function prefixes recognized by the lightweight detector.
const AGGREGATE_FUNCTION_PATTERNS: &[&str] = &[
    "SUM(",
    "COUNT(",
    "AVG(",
    "MIN(",
    "MAX(",
    "STDDEV(",
    "STDDEV_POP(",
    "VARIANCE(",
    "VAR_POP(",
    "MEDIAN(",
    "COUNT_DISTINCT(",
];

/// Supported aggregate functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AggFunc {
    Sum,
    Count,
    Avg,
    Min,
    Max,
    StdDev,
    StdDevPop,
    Variance,
    VariancePop,
    Median,
    CountDistinct,
}

impl AggFunc {
    /// Parse function name (case-insensitive).
    pub(crate) fn from_str(s: &str) -> Option<Self> {
        match s.to_uppercase().as_str() {
            "SUM" => Some(Self::Sum),
            "COUNT" => Some(Self::Count),
            "AVG" => Some(Self::Avg),
            "MIN" => Some(Self::Min),
            "MAX" => Some(Self::Max),
            "STDDEV" => Some(Self::StdDev),
            "STDDEV_POP" => Some(Self::StdDevPop),
            "VARIANCE" => Some(Self::Variance),
            "VAR_POP" => Some(Self::VariancePop),
            "MEDIAN" => Some(Self::Median),
            "COUNT_DISTINCT" => Some(Self::CountDistinct),
            _ => None,
        }
    }

    /// Apply this aggregate function to a Polars expression.
    pub(crate) fn apply(&self, expr: Expr) -> Expr {
        match self {
            Self::Sum => expr.sum(),
            Self::Count => expr.count(),
            Self::Avg => expr.mean(),
            Self::Min => expr.min(),
            Self::Max => expr.max(),
            Self::StdDev => expr.std(SAMPLE_DDOF),
            Self::StdDevPop => expr.std(POPULATION_DDOF),
            Self::Variance => expr.var(SAMPLE_DDOF),
            Self::VariancePop => expr.var(POPULATION_DDOF),
            Self::Median => expr.median(),
            // COUNT(DISTINCT x) ignores NULLs, like COUNT(x).
            Self::CountDistinct => expr.drop_nulls().n_unique(),
        }
    }

    /// Column alias for the aggregated result.
    pub(crate) fn result_alias(&self) -> &'static str {
        match self {
            Self::Sum => "sum_result",
            Self::Count => "count_result",
            Self::Avg => "avg_result",
            Self::Min => "min_result",
            Self::Max => "max_result",
            Self::StdDev => "stddev_result",
            Self::StdDevPop => "stddev_pop_result",
            Self::Variance => "variance_result",
            Self::VariancePop => "variance_pop_result",
            Self::Median => "median_result",
            Self::CountDistinct => "count_distinct_result",
        }
    }
}

/// Comparison operators for aggregate validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CompOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CompOp {
    /// Reverse the operator (for swapping operands).
    pub(crate) fn reverse(self) -> Self {
        match self {
            Self::Lt => Self::Gt,
            Self::Le => Self::Ge,
            Self::Gt => Self::Lt,
            Self::Ge => Self::Le,
            Self::Eq => Self::Eq,
            Self::Ne => Self::Ne,
        }
    }

    /// Apply comparison between two Polars expressions.
    pub(crate) fn apply(self, left: Expr, right: Expr) -> Expr {
        match self {
            Self::Eq => left.eq(right),
            Self::Ne => left.neq(right),
            Self::Lt => left.lt(right),
            Self::Le => left.lt_eq(right),
            Self::Gt => left.gt(right),
            Self::Ge => left.gt_eq(right),
        }
    }
}

/// A single aggregate expression: `AGG(column) GROUP BY col1, col2`
#[derive(Debug, Clone)]
pub(crate) struct AggregateExpr {
    pub(crate) function: AggFunc,
    /// Column to aggregate. "*" for COUNT(*).
    pub(crate) column: String,
    /// GROUP BY columns. Empty if no GROUP BY clause.
    pub(crate) group_by: Vec<String>,
}

/// Parsed aggregate validation expression.
#[derive(Debug)]
pub(crate) enum ParsedAggregateValidation {
    /// `AGG(col) GROUP BY cols OP AGG(col) GROUP BY cols`
    Comparison {
        left: AggregateExpr,
        op: CompOp,
        right: AggregateExpr,
    },
    /// `AGG(col) GROUP BY cols OP literal`
    LiteralComparison {
        aggregate: AggregateExpr,
        op: CompOp,
        literal: f64,
    },
    /// `literal OP AGG(col) GROUP BY cols`
    ReverseLiteralComparison {
        literal: f64,
        op: CompOp,
        aggregate: AggregateExpr,
    },
    /// `AGG(col) GROUP BY cols` (standalone — always passes)
    Standalone(AggregateExpr),
}

/// Check if an expression contains aggregate functions.
///
/// Uses simple pattern matching: looks for known aggregate function names
/// followed by `(` and a `GROUP BY` clause.
pub fn contains_aggregate_expression(expr_str: &str) -> bool {
    debug_assert!(MAX_AGGREGATE_EXPRESSION_BYTES > 0);
    debug_assert!(AGGREGATE_FUNCTION_PATTERNS
        .iter()
        .all(|function_pattern| function_pattern.ends_with('(')));

    if expr_str.len() > MAX_AGGREGATE_EXPRESSION_BYTES {
        return false;
    }

    let upper = expr_str.to_uppercase();
    let has_group_by = upper.contains("GROUP BY");
    let has_agg_func = AGGREGATE_FUNCTION_PATTERNS
        .iter()
        .any(|function_pattern| upper.contains(function_pattern));

    has_group_by && has_agg_func
}

/// Whether an expression calls an aggregate function (`SUM(v)`, `count (*)`, ...), with or
/// without `GROUP BY`. Such a rule reads the whole table: `SUM(v) > 100` compares every row
/// with the total, so evaluating it per streaming chunk compares with a chunk's total.
pub fn uses_aggregate_function(expr_str: &str) -> bool {
    let upper = expr_str.to_uppercase();
    AGGREGATE_FUNCTION_PATTERNS.iter().any(|function_pattern| {
        let name = function_pattern.trim_end_matches('(');
        calls_function(&upper, name)
    })
}

/// Pure: whether `upper` contains `name` as a whole identifier followed, after optional
/// spaces, by `(`.
fn calls_function(upper: &str, name: &str) -> bool {
    let is_identifier_byte = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    upper.match_indices(name).any(|(start, _)| {
        let preceded_by_identifier = upper.as_bytes()[..start]
            .last()
            .is_some_and(|byte| is_identifier_byte(*byte));
        let after = &upper[start + name.len()..];
        !preceded_by_identifier && after.trim_start().starts_with('(')
    })
}

/// Parse an aggregate validation expression string.
///
/// Grammar (informal):
/// ```text
/// validation := aggregate_expr (comp_op (aggregate_expr | literal))?
/// aggregate_expr := FUNC '(' column ')' 'GROUP' 'BY' column_list
/// column_list := column (',' column)*
/// comp_op := '=' | '!=' | '<>' | '<' | '<=' | '>' | '>='
/// literal := number
/// ```
pub(crate) fn parse_aggregate_validation(
    input: &str,
) -> Result<ParsedAggregateValidation, ExecutorError> {
    validate_expression_input(input)?;
    let tokens = tokenize(input)?;

    if let Some(validation) = try_parse_validation_with_left_aggregate(&tokens)? {
        return Ok(validation);
    }

    if let Some(validation) = try_parse_validation_with_left_literal(&tokens)? {
        return Ok(validation);
    }

    Err(parse_err(
        "expected aggregate expression (e.g., SUM(column) GROUP BY group_col)",
    ))
}

fn validate_expression_input(input: &str) -> Result<(), ExecutorError> {
    if input.is_empty() {
        return Err(ExecutorError::BoundaryViolation(
            "aggregate validation expression must not be empty".to_string(),
        ));
    }
    if input.len() > MAX_AGGREGATE_EXPRESSION_BYTES {
        return Err(ExecutorError::BoundaryViolation(format!(
            "aggregate validation expression exceeds {MAX_AGGREGATE_EXPRESSION_BYTES} byte limit"
        )));
    }
    Ok(())
}

fn try_parse_validation_with_left_aggregate(
    tokens: &[Token],
) -> Result<Option<ParsedAggregateValidation>, ExecutorError> {
    let Some((aggregate, pos)) = try_parse_aggregate_expr(tokens, 0)? else {
        return Ok(None);
    };

    if let Some((op, rhs_pos)) = try_parse_comp_op(tokens, pos) {
        return parse_validation_rhs(tokens, aggregate, op, rhs_pos).map(Some);
    }

    ensure_expression_consumed(tokens, pos, "unexpected tokens after aggregate expression")?;
    Ok(Some(ParsedAggregateValidation::Standalone(aggregate)))
}

fn parse_validation_rhs(
    tokens: &[Token],
    aggregate: AggregateExpr,
    op: CompOp,
    pos: usize,
) -> Result<ParsedAggregateValidation, ExecutorError> {
    debug_assert!(!tokens.is_empty());
    debug_assert!(pos <= tokens.len());

    if let Some((right_aggregate, end_pos)) = try_parse_aggregate_expr(tokens, pos)? {
        ensure_expression_consumed(tokens, end_pos, "unexpected tokens after expression")?;
        return Ok(ParsedAggregateValidation::Comparison {
            left: aggregate,
            op,
            right: right_aggregate,
        });
    }

    if let Some((literal, end_pos)) = try_parse_number(tokens, pos) {
        ensure_expression_consumed(tokens, end_pos, "unexpected tokens after literal")?;
        return Ok(ParsedAggregateValidation::LiteralComparison {
            aggregate,
            op,
            literal,
        });
    }

    Err(parse_err(
        "expected aggregate expression or number after comparison operator",
    ))
}

fn try_parse_validation_with_left_literal(
    tokens: &[Token],
) -> Result<Option<ParsedAggregateValidation>, ExecutorError> {
    let Some((literal, pos)) = try_parse_number(tokens, 0) else {
        return Ok(None);
    };
    let Some((op, aggregate_pos)) = try_parse_comp_op(tokens, pos) else {
        return Ok(None);
    };
    let Some((aggregate, end_pos)) = try_parse_aggregate_expr(tokens, aggregate_pos)? else {
        return Ok(None);
    };

    ensure_expression_consumed(tokens, end_pos, "unexpected tokens after expression")?;
    Ok(Some(ParsedAggregateValidation::ReverseLiteralComparison {
        literal,
        op,
        aggregate,
    }))
}

fn ensure_expression_consumed(
    tokens: &[Token],
    end_pos: usize,
    message: &str,
) -> Result<(), ExecutorError> {
    if end_pos != tokens.len() {
        return Err(parse_err(message));
    }
    Ok(())
}

/// Token types for the aggregate expression mini-lexer.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Number(f64),
    LeftParen,
    RightParen,
    Comma,
    Star,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// Skip whitespace characters, advancing position.
fn skip_whitespace(input: &[char], pos: &mut usize) {
    while *pos < input.len() && input[*pos].is_whitespace() {
        *pos = (*pos).saturating_add(1);
    }
}

/// Parse a numeric literal (including negative numbers and decimals).
fn tokenize_number(input: &[char], pos: &mut usize) -> Result<Token, ExecutorError> {
    let start = *pos;
    debug_assert!(start < input.len(), "start index should be within bounds");

    if input[*pos] == '-' {
        let Some(next_index) = (*pos).checked_add(1) else {
            return Err(parse_err("numeric literal position overflow"));
        };
        if next_index >= input.len() {
            return Err(parse_err("negative sign should not be at end"));
        }
        if !input[next_index].is_ascii_digit() {
            return Err(parse_err("negative sign should be followed by digit"));
        }
        debug_assert!(
            next_index < input.len(),
            "negative sign should not be at end"
        );
        debug_assert!(
            input[next_index].is_ascii_digit(),
            "negative sign should be followed by digit"
        );
        *pos = next_index;
    }

    while *pos < input.len() && (input[*pos].is_ascii_digit() || input[*pos] == '.') {
        *pos = (*pos).saturating_add(1);
    }

    debug_assert!(*pos > start, "should have parsed at least one character");
    let num_str: String = input[start..*pos].iter().collect();
    debug_assert!(!num_str.is_empty(), "number string should not be empty");

    let num = num_str
        .parse::<f64>()
        .map_err(|_| parse_err(&format!("invalid number: {num_str}")))?;
    if !num.is_finite() {
        return Err(parse_err(&format!(
            "numeric literal must be finite: {num_str}"
        )));
    }
    debug_assert!(num.is_finite(), "parsed number should be finite");

    Ok(Token::Number(num))
}

/// Parse a quoted identifier (backtick- or double-quoted).
fn tokenize_quoted_string(
    input: &[char],
    pos: &mut usize,
    quote_char: char,
) -> Result<Token, ExecutorError> {
    debug_assert_eq!(input[*pos], quote_char, "should start at quote character");
    *pos = (*pos).saturating_add(1); // skip opening quote

    let start = *pos;
    debug_assert!(start <= input.len(), "start should not exceed length");

    while *pos < input.len() && input[*pos] != quote_char {
        *pos = (*pos).saturating_add(1);
    }

    let ident: String = input[start..*pos].iter().collect();
    debug_assert!(start <= *pos, "start should not exceed end position");

    if *pos >= input.len() {
        return Err(parse_err("unterminated quoted identifier"));
    }

    debug_assert_eq!(input[*pos], quote_char, "should be at closing quote");
    *pos = (*pos).saturating_add(1); // skip closing quote

    if ident.is_empty() {
        return Err(parse_err("quoted identifier must not be empty"));
    }

    debug_assert!(!ident.is_empty(), "identifier should not be empty");
    Ok(Token::Ident(ident))
}

/// Parse an unquoted word (identifier/keyword).
fn tokenize_word(input: &[char], pos: &mut usize) -> Token {
    let start = *pos;
    debug_assert!(start < input.len(), "start should be within bounds");

    while *pos < input.len() && (input[*pos].is_alphanumeric() || input[*pos] == '_') {
        *pos = (*pos).saturating_add(1);
    }

    debug_assert!(*pos > start, "should have parsed at least one character");
    let ident: String = input[start..*pos].iter().collect();
    debug_assert!(!ident.is_empty(), "identifier should not be empty");

    Token::Ident(ident)
}

/// Tokenize input for aggregate expression parsing.
fn tokenize(input: &str) -> Result<Vec<Token>, ExecutorError> {
    validate_expression_input(input)?;

    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::with_capacity(INITIAL_TOKEN_CAPACITY_ITEMS);
    let mut pos = 0;

    while let Some(token) = next_token(&chars, &mut pos)? {
        tokens.push(token);
    }

    Ok(tokens)
}

fn next_token(input: &[char], pos: &mut usize) -> Result<Option<Token>, ExecutorError> {
    debug_assert!(*pos <= input.len());
    debug_assert!(MAX_GROUP_BY_COLUMNS > 0);

    skip_whitespace(input, pos);
    if *pos >= input.len() {
        return Ok(None);
    }

    if let Some(token) = tokenize_punctuation(input, pos) {
        return Ok(Some(token));
    }
    if is_number_start(input, *pos) {
        return tokenize_number(input, pos).map(Some);
    }
    if matches!(input[*pos], '`' | '"') {
        return tokenize_quoted_string(input, pos, input[*pos]).map(Some);
    }
    if input[*pos].is_alphanumeric() || input[*pos] == '_' {
        return Ok(Some(tokenize_word(input, pos)));
    }

    Err(parse_err(&format!(
        "unexpected character: '{}'",
        input[*pos]
    )))
}

fn tokenize_punctuation(input: &[char], pos: &mut usize) -> Option<Token> {
    debug_assert!(!input.is_empty());
    debug_assert!(*pos < input.len());

    let current = input[*pos];
    let next = (*pos)
        .checked_add(1)
        .and_then(|next_index| input.get(next_index))
        .copied();

    let token = match (current, next) {
        ('(', _) => Token::LeftParen,
        (')', _) => Token::RightParen,
        (',', _) => Token::Comma,
        ('*', _) => Token::Star,
        ('=', Some('=')) => {
            *pos = (*pos).saturating_add(1);
            Token::Eq
        }
        ('=', _) => Token::Eq,
        ('!', Some('=')) => {
            *pos = (*pos).saturating_add(1);
            Token::Ne
        }
        ('<', Some('=')) => {
            *pos = (*pos).saturating_add(1);
            Token::Le
        }
        ('<', Some('>')) => {
            *pos = (*pos).saturating_add(1);
            Token::Ne
        }
        ('<', _) => Token::Lt,
        ('>', Some('=')) => {
            *pos = (*pos).saturating_add(1);
            Token::Ge
        }
        ('>', _) => Token::Gt,
        _ => return None,
    };

    *pos = (*pos).saturating_add(1);
    Some(token)
}

fn is_number_start(input: &[char], pos: usize) -> bool {
    let Some(current) = input.get(pos) else {
        return false;
    };
    let next = pos
        .checked_add(1)
        .and_then(|next_index| input.get(next_index));

    current.is_ascii_digit() || (*current == '-' && next.is_some_and(|next| next.is_ascii_digit()))
}

/// Try to parse an aggregate expression starting at `pos`.
/// Returns `(AggregateExpr, next_pos)` or None if it doesn't match.
fn try_parse_aggregate_expr(
    tokens: &[Token],
    pos: usize,
) -> Result<Option<(AggregateExpr, usize)>, ExecutorError> {
    let Some((function, mut next_pos)) = parse_aggregate_function(tokens, pos) else {
        return Ok(None);
    };
    let column = parse_aggregate_column(tokens, &mut next_pos)?;
    consume_right_paren(tokens, &mut next_pos)?;
    consume_group_by(tokens, &mut next_pos)?;
    let group_by = parse_group_by_columns(tokens, &mut next_pos)?;

    Ok(Some((
        AggregateExpr {
            function,
            column,
            group_by,
        },
        next_pos,
    )))
}

fn parse_aggregate_function(tokens: &[Token], pos: usize) -> Option<(AggFunc, usize)> {
    let Token::Ident(name) = tokens.get(pos)? else {
        return None;
    };
    let function = AggFunc::from_str(name)?;

    let left_paren_index = pos.checked_add(1)?;
    if tokens.get(left_paren_index) != Some(&Token::LeftParen) {
        return None;
    }

    let next_index = pos.checked_add(2)?;
    Some((function, next_index))
}

fn parse_aggregate_column(tokens: &[Token], pos: &mut usize) -> Result<String, ExecutorError> {
    let Some(token) = tokens.get(*pos) else {
        return Err(parse_err(
            "unexpected end of expression in aggregate function",
        ));
    };

    let column = match token {
        Token::Ident(name) if !name.is_empty() => name.clone(),
        Token::Ident(_) => return Err(parse_err("aggregate column name must not be empty")),
        Token::Star => "*".to_string(),
        _ => return Err(parse_err("expected column name in aggregate function")),
    };
    *pos = (*pos).saturating_add(1);
    Ok(column)
}

fn consume_right_paren(tokens: &[Token], pos: &mut usize) -> Result<(), ExecutorError> {
    if tokens.get(*pos) != Some(&Token::RightParen) {
        return Err(parse_err("expected ')' after aggregate function argument"));
    }
    *pos = (*pos).saturating_add(1);
    Ok(())
}

fn consume_group_by(tokens: &[Token], pos: &mut usize) -> Result<(), ExecutorError> {
    let is_group =
        matches!(tokens.get(*pos), Some(Token::Ident(word)) if word.eq_ignore_ascii_case("GROUP"));
    let by_index = (*pos).checked_add(1);
    let is_by = matches!(by_index.and_then(|index| tokens.get(index)), Some(Token::Ident(word)) if word.eq_ignore_ascii_case("BY"));
    if !is_group || !is_by {
        return Err(parse_err("expected GROUP BY after aggregate function"));
    }

    *pos = (*pos).saturating_add(2);
    Ok(())
}

fn parse_group_by_columns(tokens: &[Token], pos: &mut usize) -> Result<Vec<String>, ExecutorError> {
    debug_assert!(*pos <= tokens.len());
    debug_assert!(MAX_GROUP_BY_COLUMNS > 0);

    let remaining_token_count = tokens.len().saturating_sub(*pos);
    let group_by_column_count = remaining_token_count.min(MAX_GROUP_BY_COLUMNS);
    let mut group_by = Vec::with_capacity(group_by_column_count);

    let mut is_waiting_for_column = true;

    while *pos < tokens.len() {
        match tokens.get(*pos) {
            Some(Token::Ident(name)) if is_rhs_aggregate_start(tokens, *pos, name) => break,
            Some(Token::Ident(name)) if is_group_by_restart(tokens, *pos, name) => break,
            Some(Token::Ident(name)) => {
                if !is_waiting_for_column {
                    return Err(parse_err("GROUP BY columns must be separated by commas"));
                }
                if name.is_empty() {
                    return Err(parse_err("GROUP BY column name must not be empty"));
                }
                if group_by.len() == MAX_GROUP_BY_COLUMNS {
                    return Err(parse_err(&format!(
                        "too many GROUP BY columns (max {MAX_GROUP_BY_COLUMNS})"
                    )));
                }
                group_by.push(name.clone());
                *pos = (*pos).saturating_add(1);
                is_waiting_for_column = false;
            }
            Some(Token::Comma) => {
                if is_waiting_for_column {
                    return Err(parse_err("GROUP BY comma must follow a column name"));
                }
                *pos = (*pos).saturating_add(1);
                is_waiting_for_column = true;
            }
            _ => break,
        }
    }

    if group_by.is_empty() {
        return Err(parse_err("GROUP BY requires at least one column"));
    }
    if is_waiting_for_column {
        return Err(parse_err("GROUP BY must not end with a comma"));
    }

    Ok(group_by)
}

fn is_rhs_aggregate_start(tokens: &[Token], pos: usize, name: &str) -> bool {
    let has_left_paren = pos
        .checked_add(1)
        .and_then(|left_paren_index| tokens.get(left_paren_index))
        == Some(&Token::LeftParen);

    AggFunc::from_str(name).is_some() && has_left_paren
}

fn is_group_by_restart(tokens: &[Token], pos: usize, name: &str) -> bool {
    let by_index = pos.checked_add(1);

    name.eq_ignore_ascii_case("GROUP")
        && matches!(by_index.and_then(|index| tokens.get(index)), Some(Token::Ident(word)) if word.eq_ignore_ascii_case("BY"))
}

/// Try to parse a comparison operator at `pos`.
fn try_parse_comp_op(tokens: &[Token], pos: usize) -> Option<(CompOp, usize)> {
    if pos >= tokens.len() {
        return None;
    }
    let next_index = pos.saturating_add(1);
    match &tokens[pos] {
        Token::Eq => Some((CompOp::Eq, next_index)),
        Token::Ne => Some((CompOp::Ne, next_index)),
        Token::Lt => Some((CompOp::Lt, next_index)),
        Token::Le => Some((CompOp::Le, next_index)),
        Token::Gt => Some((CompOp::Gt, next_index)),
        Token::Ge => Some((CompOp::Ge, next_index)),
        _ => None,
    }
}

/// Try to parse a number at `pos`.
fn try_parse_number(tokens: &[Token], pos: usize) -> Option<(f64, usize)> {
    if pos >= tokens.len() {
        return None;
    }
    let next_index = pos.saturating_add(1);
    match &tokens[pos] {
        Token::Number(n) => Some((*n, next_index)),
        _ => None,
    }
}

fn parse_err(msg: &str) -> ExecutorError {
    ExecutorError::ValidationFailed(format!("Failed to parse aggregate expression: {msg}"))
}

#[cfg(test)]
mod tests {
    use super::{parse_aggregate_validation, AggFunc, CompOp, ParsedAggregateValidation};
    use crate::executor::ExecutorError;
    use polars::prelude::*;

    #[test]
    fn aggregate_literal_comparison_parses() -> Result<(), String> {
        let parsed = parse_aggregate_validation("COUNT(*) GROUP BY category >= 10")
            .map_err(|error| format!("expected valid aggregate expression: {error:?}"))?;

        let ParsedAggregateValidation::LiteralComparison {
            aggregate,
            op,
            literal: threshold_count,
        } = parsed
        else {
            return Err(format!("expected literal comparison, got: {parsed:?}"));
        };

        assert_eq!(aggregate.function, AggFunc::Count);
        assert_eq!(aggregate.column, "*");
        assert_eq!(aggregate.group_by, vec!["category".to_string()]);
        assert_eq!(op, CompOp::Ge);
        assert_eq!(threshold_count, 10.0);
        Ok(())
    }

    #[test]
    fn aggregate_calls_are_found_with_or_without_group_by() {
        for expression in [
            "SUM(amount) > 100",
            "count (*) = 6",
            "amount <= MAX(amount) / 2",
            "COUNT_DISTINCT(id) = COUNT(*)",
            "AVG(score) GROUP BY team > 3",
        ] {
            assert!(super::uses_aggregate_function(expression), "{expression}");
        }
        for expression in [
            "amount > 0",
            "sum_total > 0",
            "max_score >= 10",
            "LENGTH(name) > 3",
            "summary IS NOT NULL",
        ] {
            assert!(!super::uses_aggregate_function(expression), "{expression}");
        }
    }

    #[test]
    fn over_limit_input_fails_closed() -> Result<(), String> {
        let input = "x".repeat(super::MAX_AGGREGATE_EXPRESSION_BYTES.saturating_add(1));
        let error = parse_aggregate_validation(&input)
            .err()
            .ok_or_else(|| "expected boundary violation".to_string())?;

        if matches!(error, ExecutorError::BoundaryViolation(_)) {
            return Ok(());
        }

        Err(format!("expected boundary violation, got: {error:?}"))
    }

    #[test]
    fn malformed_quoted_identifiers_fail_closed() {
        assert!(parse_aggregate_validation("SUM(`unterminated) GROUP BY category").is_err());
        assert!(parse_aggregate_validation("SUM(``) GROUP BY category").is_err());
        assert!(parse_aggregate_validation("SUM(amount) GROUP BY ``").is_err());
    }

    #[test]
    fn double_quoted_identifiers_parse_like_backticks() -> Result<(), String> {
        // The expression language and the stdlib helpers quote special column names with
        // double quotes; the aggregate mini-lexer used to accept only backticks.
        let parsed = parse_aggregate_validation("COUNT(\"api-key\") GROUP BY \"api-key\" <= 1")
            .map_err(|error| format!("double-quoted aggregate should parse: {error:?}"))?;
        let ParsedAggregateValidation::LiteralComparison { aggregate, .. } = parsed else {
            return Err(format!("expected literal comparison, got: {parsed:?}"));
        };
        assert_eq!(aggregate.column, "api-key");
        assert_eq!(aggregate.group_by, vec!["api-key".to_string()]);

        assert!(parse_aggregate_validation("SUM(\"unterminated) GROUP BY category").is_err());
        assert!(parse_aggregate_validation("SUM(\"\") GROUP BY category").is_err());
        Ok(())
    }

    #[test]
    fn malformed_group_by_separators_fail_closed() {
        assert!(parse_aggregate_validation("SUM(amount) GROUP BY category,").is_err());
        assert!(parse_aggregate_validation("SUM(amount) GROUP BY category,,region").is_err());
        assert!(parse_aggregate_validation("SUM(amount) GROUP BY category region").is_err());
    }

    #[test]
    fn non_finite_numeric_literal_fails_closed() {
        let huge_numeric_literal = "9".repeat(400);
        let expression = format!("SUM(amount) GROUP BY category > {huge_numeric_literal}");

        assert!(parse_aggregate_validation(&expression).is_err());
    }

    #[test]
    fn population_statistics_divide_by_the_row_count() -> Result<(), String> {
        let frame = df!["v" => [2.0_f64, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]]
            .map_err(|error| format!("fixture should build: {error}"))?;
        let result = frame
            .lazy()
            .select([
                AggFunc::StdDevPop.apply(col("v")).alias("std_pop"),
                AggFunc::VariancePop.apply(col("v")).alias("var_pop"),
                AggFunc::Variance.apply(col("v")).alias("var_sample"),
            ])
            .collect()
            .map_err(|error| format!("statistics should collect: {error}"))?;
        let value = |name: &str| -> Result<f64, String> {
            result
                .column(name)
                .map_err(|error| error.to_string())?
                .f64()
                .map_err(|error| error.to_string())?
                .get(0)
                .ok_or_else(|| format!("{name} is null"))
        };

        assert_eq!(value("std_pop")?, 2.0);
        assert_eq!(value("var_pop")?, 4.0);
        assert!((value("var_sample")? - 32.0 / 7.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn count_distinct_ignores_nulls() -> Result<(), String> {
        let frame = df!["v" => [Some(1_i64), Some(1), Some(2), None]]
            .map_err(|error| format!("fixture should build: {error}"))?;
        let result = frame
            .lazy()
            .select([AggFunc::CountDistinct.apply(col("v")).alias("n")])
            .collect()
            .map_err(|error| format!("count should collect: {error}"))?;
        let distinct = result
            .column("n")
            .and_then(|column| column.cast(&DataType::Int64))
            .map_err(|error| format!("count column: {error}"))?;

        assert_eq!(
            distinct.i64().map_err(|error| error.to_string())?.get(0),
            Some(2)
        );
        Ok(())
    }
}
