//! Pure logic for the SQL query editor component.
//!
//! # FCIS: Functional Core
//!
//! All functions are pure — no I/O, no signals, no platform deps.
//! The component layer calls these for validation, completions, and templates.

use crate::numeric_casts::bounded_u64_to_usize;
use std::collections::HashMap;

const TEMPLATE_COLUMN_COUNT_MAX: usize = 3;

/// Result of validating a SQL query string.
#[derive(Debug, Clone, PartialEq)]
pub struct SqlQueryValidation {
    /// Whether the query parsed without errors.
    pub is_valid: bool,
    /// Human-readable error message, if any.
    pub error: Option<String>,
    /// Columns referenced in SELECT clause (best-effort extraction).
    pub select_columns: Vec<String>,
    /// Tables referenced in FROM clause.
    pub tables_referenced: Vec<String>,
    /// Which SQL clauses are present (GROUP BY, ORDER BY, etc.).
    pub clauses_present: Vec<SqlClause>,
}

/// SQL clauses that can appear in a query.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SqlClause {
    Select,
    From,
    Where,
    GroupBy,
    Having,
    OrderBy,
    Limit,
    Join,
    Distinct,
}

impl SqlClause {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Select => "SELECT",
            Self::From => "FROM",
            Self::Where => "WHERE",
            Self::GroupBy => "GROUP BY",
            Self::Having => "HAVING",
            Self::OrderBy => "ORDER BY",
            Self::Limit => "LIMIT",
            Self::Join => "JOIN",
            Self::Distinct => "DISTINCT",
        }
    }
}

/// A SQL template the user can insert.
#[derive(Debug, Clone, PartialEq)]
pub struct SqlTemplate {
    pub name: &'static str,
    pub description: &'static str,
    pub category: SqlTemplateCategory,
    pub pattern: &'static str,
}

/// Values used to expand a SQL template pattern.
#[derive(Debug, Clone, Copy)]
pub struct SqlTemplateExpansion<'a> {
    pub pattern: &'a str,
    pub table_name: &'a str,
    pub columns: &'a [String],
    pub additional_tables: &'a [String],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlTemplateCategory {
    Basic,
    Aggregate,
    Filter,
    Join,
}

impl SqlTemplateCategory {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Aggregate => "Aggregate",
            Self::Filter => "Filter",
            Self::Join => "Join",
        }
    }

    pub const ALL: &'static [Self] = &[Self::Basic, Self::Aggregate, Self::Filter, Self::Join];
}

/// Context for SQL statement completion — which clause the cursor is in.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlStatementContext {
    /// Empty or before SELECT keyword.
    Empty,
    /// After SELECT — suggest columns, *, functions.
    SelectList,
    /// After FROM — suggest table names.
    FromClause,
    /// After WHERE — delegate to expression autocomplete.
    WhereClause,
    /// After GROUP BY — suggest columns.
    GroupByClause,
    /// After HAVING — suggest aggregate expressions.
    HavingClause,
    /// After ORDER BY — suggest columns + ASC/DESC.
    OrderByClause,
    /// After LIMIT — suggest numbers.
    LimitClause,
    /// After JOIN — suggest table names.
    JoinClause,
    /// After ON — suggest join conditions.
    OnClause,
}

/// A completion suggestion for full SQL statements.
#[derive(Debug, Clone, PartialEq)]
pub struct SqlCompletion {
    pub text: String,
    pub display: String,
    pub description: String,
    pub kind: SqlCompletionKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SqlCompletionKind {
    Column,
    Table,
    Keyword,
    Function,
    Snippet,
}

// =============================================================================
// Validation
// =============================================================================

/// Validate a SQL query string by attempting to parse it with sqlparser.
///
/// Returns structural information about the query even when valid,
/// so the UI can show clause badges and column references.
pub fn validate_sql_query(sql: &str) -> SqlQueryValidation {
    let trimmed = sql.trim();
    debug_assert_eq!(trimmed, trimmed.trim());
    debug_assert!(trimmed.len() <= sql.len());

    if trimmed.is_empty() {
        return SqlQueryValidation {
            is_valid: false,
            error: Some("SQL query is required".to_string()),
            select_columns: vec![],
            tables_referenced: vec![],
            clauses_present: vec![],
        };
    }

    use sqlparser::dialect::GenericDialect;
    use sqlparser::parser::Parser;

    match Parser::parse_sql(&GenericDialect {}, trimmed) {
        Ok(statements) => {
            if statements.is_empty() {
                return SqlQueryValidation {
                    is_valid: false,
                    error: Some("No SQL statement found".to_string()),
                    select_columns: vec![],
                    tables_referenced: vec![],
                    clauses_present: vec![],
                };
            }
            let stmt = &statements[0];
            extract_query_info(stmt)
        }
        Err(e) => SqlQueryValidation {
            is_valid: false,
            error: Some(simplify_parse_error(&e.to_string())),
            select_columns: vec![],
            tables_referenced: vec![],
            clauses_present: extract_clauses_from_text(trimmed),
        },
    }
}

/// Simplify sqlparser error messages for display.
fn simplify_parse_error(raw: &str) -> String {
    // Strip "sql parser error: " prefix
    let msg = raw.strip_prefix("sql parser error: ").unwrap_or(raw);
    // Capitalize first letter
    let mut chars = msg.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => msg.to_string(),
    }
}

/// Extract query info from a successfully parsed statement.
fn extract_query_info(stmt: &sqlparser::ast::Statement) -> SqlQueryValidation {
    use sqlparser::ast::Statement;

    match stmt {
        Statement::Query(query) => extract_select_info(query),
        _ => SqlQueryValidation {
            is_valid: false,
            error: Some("Only SELECT queries are supported".to_string()),
            select_columns: vec![],
            tables_referenced: vec![],
            clauses_present: vec![],
        },
    }
}

/// Extract info from a parsed SELECT query.
fn extract_select_info(query: &sqlparser::ast::Query) -> SqlQueryValidation {
    use sqlparser::ast::SetExpr;

    let mut clauses = vec![SqlClause::Select];
    let mut select_columns = vec![];
    let mut tables = vec![];
    debug_assert!(clauses.contains(&SqlClause::Select));
    debug_assert!(select_columns.is_empty());

    if let SetExpr::Select(select) = &*query.body {
        // Extract SELECT columns
        for item in &select.projection {
            select_columns.push(format!("{item}"));
        }

        // Check DISTINCT
        if select.distinct.is_some() {
            clauses.push(SqlClause::Distinct);
        }

        // Extract FROM tables
        if !select.from.is_empty() {
            clauses.push(SqlClause::From);
            for table in &select.from {
                tables.push(format!("{}", table.relation));
                for join in &table.joins {
                    tables.push(format!("{}", join.relation));
                    clauses.push(SqlClause::Join);
                }
            }
        }

        // Check WHERE
        if select.selection.is_some() {
            clauses.push(SqlClause::Where);
        }

        // Check GROUP BY
        if !matches!(&select.group_by, sqlparser::ast::GroupByExpr::Expressions(v) if v.is_empty())
        {
            clauses.push(SqlClause::GroupBy);
        }

        // Check HAVING
        if select.having.is_some() {
            clauses.push(SqlClause::Having);
        }
    }

    // Check ORDER BY
    if !query.order_by.is_empty() {
        clauses.push(SqlClause::OrderBy);
    }

    // Check LIMIT
    if query.limit.is_some() {
        clauses.push(SqlClause::Limit);
    }

    SqlQueryValidation {
        is_valid: true,
        error: None,
        select_columns,
        tables_referenced: tables,
        clauses_present: clauses,
    }
}

/// Best-effort clause detection from raw text when parsing fails.
/// Lets the UI show partial feedback during typing.
fn extract_clauses_from_text(sql: &str) -> Vec<SqlClause> {
    let upper = sql.to_uppercase();

    // Order matters — check keywords that appear in SQL
    let checks: &[(&str, SqlClause)] = &[
        ("SELECT", SqlClause::Select),
        ("DISTINCT", SqlClause::Distinct),
        ("FROM", SqlClause::From),
        ("WHERE", SqlClause::Where),
        ("GROUP BY", SqlClause::GroupBy),
        ("HAVING", SqlClause::Having),
        ("ORDER BY", SqlClause::OrderBy),
        ("LIMIT", SqlClause::Limit),
        ("JOIN", SqlClause::Join),
    ];
    let mut clauses = Vec::with_capacity(checks.len());
    debug_assert!(!checks.is_empty());
    debug_assert_eq!(clauses.capacity(), checks.len());

    for (keyword, clause) in checks {
        if upper.contains(keyword) {
            clauses.push(clause.clone());
        }
    }

    clauses
}

// =============================================================================
// Context Detection (for completions)
// =============================================================================

/// Determine which part of a SQL statement the cursor is in.
pub fn detect_sql_context(sql: &str, cursor_pos: u64) -> SqlStatementContext {
    debug_assert!(sql.is_char_boundary(sql.len()));

    let cursor_pos = bounded_u64_to_usize(cursor_pos, sql.len());
    debug_assert!(cursor_pos <= sql.len());
    debug_assert!(sql.is_char_boundary(cursor_pos));

    let up_to_cursor = &sql[..cursor_pos];
    let upper = up_to_cursor.to_uppercase();

    if upper.trim().is_empty() {
        return SqlStatementContext::Empty;
    }

    // Find the last SQL keyword before cursor to determine context.
    // Check in reverse priority order (last keyword wins).
    let keyword_positions: &[(&str, SqlStatementContext)] = &[
        ("ON ", SqlStatementContext::OnClause),
        ("LIMIT ", SqlStatementContext::LimitClause),
        ("ORDER BY ", SqlStatementContext::OrderByClause),
        ("HAVING ", SqlStatementContext::HavingClause),
        ("GROUP BY ", SqlStatementContext::GroupByClause),
        ("WHERE ", SqlStatementContext::WhereClause),
        ("JOIN ", SqlStatementContext::JoinClause),
        ("FROM ", SqlStatementContext::FromClause),
        ("SELECT ", SqlStatementContext::SelectList),
    ];

    let mut best_pos: Option<usize> = None;
    let mut best_ctx = SqlStatementContext::Empty;

    for (kw, ctx) in keyword_positions {
        if let Some(pos) = upper.rfind(kw) {
            match best_pos {
                Some(current_best) if pos <= current_best => {}
                _ => {
                    best_pos = Some(pos);
                    best_ctx = ctx.clone();
                }
            }
        }
    }

    best_ctx
}

/// Generate completions for a SQL statement at a given cursor position.
pub fn generate_sql_completions(
    sql: &str,
    cursor_pos: u64,
    columns: &[String],
    table_name: &str,
    additional_tables: &[String],
) -> Vec<SqlCompletion> {
    debug_assert!(sql.is_char_boundary(sql.len()));
    debug_assert!(table_name.is_char_boundary(table_name.len()));

    let context = detect_sql_context(sql, cursor_pos);
    let partial = extract_partial_token(sql, cursor_pos);

    let mut completions = match context {
        SqlStatementContext::Empty => completions_for_empty(),
        SqlStatementContext::SelectList => completions_for_select(columns),
        SqlStatementContext::FromClause => completions_for_from(table_name, additional_tables),
        SqlStatementContext::WhereClause => completions_for_where(columns),
        SqlStatementContext::GroupByClause => completions_for_group_by(columns),
        SqlStatementContext::HavingClause => completions_for_having(columns),
        SqlStatementContext::OrderByClause => completions_for_order_by(columns),
        SqlStatementContext::LimitClause => completions_for_limit(),
        SqlStatementContext::JoinClause => completions_for_from(table_name, additional_tables),
        SqlStatementContext::OnClause => completions_for_on(columns, table_name),
    };

    // Filter by partial token
    if !partial.is_empty() {
        let partial_upper = partial.to_uppercase();
        completions.retain(|c| c.text.to_uppercase().starts_with(&partial_upper));
    }

    completions
}

/// Extract the partial token at cursor position for filtering.
fn extract_partial_token(sql: &str, cursor_pos: u64) -> String {
    let cursor_pos = bounded_u64_to_usize(cursor_pos, sql.len());
    let up_to_cursor = &sql[..cursor_pos];
    // Walk backwards from cursor until we hit a delimiter
    let token_start = up_to_cursor
        .rfind(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .map(|pos| pos.saturating_add(1))
        .unwrap_or(0);
    up_to_cursor[token_start..].to_string()
}

fn completions_for_empty() -> Vec<SqlCompletion> {
    vec![SqlCompletion {
        text: "SELECT ".to_string(),
        display: "SELECT".to_string(),
        description: "Start a query".to_string(),
        kind: SqlCompletionKind::Keyword,
    }]
}

fn completions_for_select(columns: &[String]) -> Vec<SqlCompletion> {
    let mut completions = vec![
        SqlCompletion {
            text: "* ".to_string(),
            display: "*".to_string(),
            description: "All columns".to_string(),
            kind: SqlCompletionKind::Keyword,
        },
        SqlCompletion {
            text: "DISTINCT ".to_string(),
            display: "DISTINCT".to_string(),
            description: "Unique rows only".to_string(),
            kind: SqlCompletionKind::Keyword,
        },
    ];
    debug_assert!(completions.iter().any(|completion| completion.text == "* "));
    debug_assert!(completions
        .iter()
        .any(|completion| completion.text == "DISTINCT "));

    // Column names
    for col in columns {
        completions.push(SqlCompletion {
            text: col.clone(),
            display: col.clone(),
            description: "Column".to_string(),
            kind: SqlCompletionKind::Column,
        });
    }

    // Aggregate functions
    for (func, desc) in &[
        ("COUNT", "Count rows"),
        ("SUM", "Sum values"),
        ("AVG", "Average value"),
        ("MIN", "Minimum value"),
        ("MAX", "Maximum value"),
    ] {
        completions.push(SqlCompletion {
            text: format!("{func}("),
            display: format!("{func}()"),
            description: desc.to_string(),
            kind: SqlCompletionKind::Function,
        });
    }

    // Next-clause keywords
    completions.push(SqlCompletion {
        text: "FROM ".to_string(),
        display: "FROM".to_string(),
        description: "Specify source table".to_string(),
        kind: SqlCompletionKind::Keyword,
    });

    completions
}

fn completions_for_from(table_name: &str, additional_tables: &[String]) -> Vec<SqlCompletion> {
    let mut completions = vec![SqlCompletion {
        text: format!("{table_name} "),
        display: table_name.to_string(),
        description: "Input table".to_string(),
        kind: SqlCompletionKind::Table,
    }];
    debug_assert!(!completions.is_empty());
    debug_assert!(matches!(
        completions.first(),
        Some(completion) if completion.kind == SqlCompletionKind::Table
    ));

    for t in additional_tables {
        completions.push(SqlCompletion {
            text: format!("{t} "),
            display: t.clone(),
            description: "Additional table".to_string(),
            kind: SqlCompletionKind::Table,
        });
    }

    // Next-clause keywords
    for (kw, desc) in &[
        ("WHERE", "Filter rows"),
        ("JOIN", "Join another table"),
        ("LEFT JOIN", "Left outer join"),
        ("GROUP BY", "Group rows"),
        ("ORDER BY", "Sort results"),
        ("LIMIT", "Limit row count"),
    ] {
        completions.push(SqlCompletion {
            text: format!("{kw} "),
            display: kw.to_string(),
            description: desc.to_string(),
            kind: SqlCompletionKind::Keyword,
        });
    }

    completions
}

fn completions_for_where(columns: &[String]) -> Vec<SqlCompletion> {
    let mut completions: Vec<SqlCompletion> = columns
        .iter()
        .map(|col| SqlCompletion {
            text: col.clone(),
            display: col.clone(),
            description: "Column".to_string(),
            kind: SqlCompletionKind::Column,
        })
        .collect();
    debug_assert_eq!(completions.len(), columns.len());
    debug_assert!(completions
        .iter()
        .all(|completion| completion.kind == SqlCompletionKind::Column));

    for (kw, desc) in &[
        ("AND", "Logical AND"),
        ("OR", "Logical OR"),
        ("NOT", "Logical NOT"),
        ("IN", "Value in list"),
        ("BETWEEN", "Value in range"),
        ("LIKE", "Pattern match"),
        ("IS NULL", "Check null"),
        ("IS NOT NULL", "Check not null"),
        ("GROUP BY", "Group rows"),
        ("ORDER BY", "Sort results"),
    ] {
        completions.push(SqlCompletion {
            text: format!("{kw} "),
            display: kw.to_string(),
            description: desc.to_string(),
            kind: SqlCompletionKind::Keyword,
        });
    }

    completions
}

fn completions_for_group_by(columns: &[String]) -> Vec<SqlCompletion> {
    let mut completions: Vec<SqlCompletion> = columns
        .iter()
        .map(|col| SqlCompletion {
            text: col.clone(),
            display: col.clone(),
            description: "Column".to_string(),
            kind: SqlCompletionKind::Column,
        })
        .collect();
    debug_assert_eq!(completions.len(), columns.len());
    debug_assert!(completions
        .iter()
        .all(|completion| completion.kind == SqlCompletionKind::Column));

    completions.push(SqlCompletion {
        text: "HAVING ".to_string(),
        display: "HAVING".to_string(),
        description: "Filter groups".to_string(),
        kind: SqlCompletionKind::Keyword,
    });
    completions.push(SqlCompletion {
        text: "ORDER BY ".to_string(),
        display: "ORDER BY".to_string(),
        description: "Sort results".to_string(),
        kind: SqlCompletionKind::Keyword,
    });

    completions
}

fn completions_for_having(columns: &[String]) -> Vec<SqlCompletion> {
    let aggregate_functions = [
        ("COUNT", "Count rows"),
        ("SUM", "Sum values"),
        ("AVG", "Average value"),
        ("MIN", "Minimum value"),
        ("MAX", "Maximum value"),
    ];
    let cap = aggregate_functions.len().saturating_add(columns.len());
    let mut completions = Vec::with_capacity(cap);
    for (func, desc) in &aggregate_functions {
        completions.push(SqlCompletion {
            text: format!("{func}("),
            display: format!("{func}()"),
            description: desc.to_string(),
            kind: SqlCompletionKind::Function,
        });
    }
    assert_eq!(completions.len(), aggregate_functions.len());

    for col in columns {
        completions.push(SqlCompletion {
            text: col.clone(),
            display: col.clone(),
            description: "Column".to_string(),
            kind: SqlCompletionKind::Column,
        });
    }

    assert_eq!(completions.len(), cap);
    completions
}

fn completions_for_order_by(columns: &[String]) -> Vec<SqlCompletion> {
    let mut completions: Vec<SqlCompletion> = columns
        .iter()
        .map(|col| SqlCompletion {
            text: col.clone(),
            display: col.clone(),
            description: "Column".to_string(),
            kind: SqlCompletionKind::Column,
        })
        .collect();
    debug_assert_eq!(completions.len(), columns.len());
    debug_assert!(completions
        .iter()
        .all(|completion| completion.kind == SqlCompletionKind::Column));

    completions.push(SqlCompletion {
        text: "ASC".to_string(),
        display: "ASC".to_string(),
        description: "Ascending".to_string(),
        kind: SqlCompletionKind::Keyword,
    });
    completions.push(SqlCompletion {
        text: "DESC".to_string(),
        display: "DESC".to_string(),
        description: "Descending".to_string(),
        kind: SqlCompletionKind::Keyword,
    });
    completions.push(SqlCompletion {
        text: "LIMIT ".to_string(),
        display: "LIMIT".to_string(),
        description: "Limit row count".to_string(),
        kind: SqlCompletionKind::Keyword,
    });

    completions
}

fn completions_for_limit() -> Vec<SqlCompletion> {
    [10, 50, 100, 500, 1000]
        .iter()
        .map(|n| SqlCompletion {
            text: n.to_string(),
            display: n.to_string(),
            description: format!("Limit to {n} rows"),
            kind: SqlCompletionKind::Snippet,
        })
        .collect()
}

fn completions_for_on(columns: &[String], table_name: &str) -> Vec<SqlCompletion> {
    columns
        .iter()
        .map(|col| SqlCompletion {
            text: format!("{table_name}.{col}"),
            display: format!("{table_name}.{col}"),
            description: "Join column".to_string(),
            kind: SqlCompletionKind::Column,
        })
        .collect()
}

// =============================================================================
// Templates
// =============================================================================

/// All available SQL query templates.
pub const SQL_TEMPLATES: &[SqlTemplate] = &[
    // Basic
    SqlTemplate {
        name: "Select all",
        description: "Retrieve all columns",
        category: SqlTemplateCategory::Basic,
        pattern: "SELECT * FROM {table}",
    },
    SqlTemplate {
        name: "Select columns",
        description: "Pick specific columns",
        category: SqlTemplateCategory::Basic,
        pattern: "SELECT {columns} FROM {table}",
    },
    SqlTemplate {
        name: "Rename column",
        description: "Select with alias",
        category: SqlTemplateCategory::Basic,
        pattern: "SELECT {col} AS new_name FROM {table}",
    },
    SqlTemplate {
        name: "Limit rows",
        description: "Return first N rows",
        category: SqlTemplateCategory::Basic,
        pattern: "SELECT * FROM {table} LIMIT 100",
    },
    SqlTemplate {
        name: "Distinct values",
        description: "Unique rows only",
        category: SqlTemplateCategory::Basic,
        pattern: "SELECT DISTINCT {col} FROM {table}",
    },
    // Aggregate
    SqlTemplate {
        name: "Count rows",
        description: "Count total rows",
        category: SqlTemplateCategory::Aggregate,
        pattern: "SELECT COUNT(*) AS total FROM {table}",
    },
    SqlTemplate {
        name: "Group and count",
        description: "Count by category",
        category: SqlTemplateCategory::Aggregate,
        pattern: "SELECT {col}, COUNT(*) AS count FROM {table} GROUP BY {col}",
    },
    SqlTemplate {
        name: "Sum by group",
        description: "Sum values per group",
        category: SqlTemplateCategory::Aggregate,
        pattern: "SELECT {col}, SUM({col2}) AS total FROM {table} GROUP BY {col}",
    },
    SqlTemplate {
        name: "Average by group",
        description: "Average values per group",
        category: SqlTemplateCategory::Aggregate,
        pattern: "SELECT {col}, AVG({col2}) AS average FROM {table} GROUP BY {col}",
    },
    SqlTemplate {
        name: "Top N per group",
        description: "Group, aggregate, and limit",
        category: SqlTemplateCategory::Aggregate,
        pattern: "SELECT {col}, COUNT(*) AS count FROM {table} GROUP BY {col} ORDER BY count DESC LIMIT 10",
    },
    // Filter
    SqlTemplate {
        name: "Filter by value",
        description: "Rows matching a condition",
        category: SqlTemplateCategory::Filter,
        pattern: "SELECT * FROM {table} WHERE {col} = 'value'",
    },
    SqlTemplate {
        name: "Filter and sort",
        description: "Filter then order results",
        category: SqlTemplateCategory::Filter,
        pattern: "SELECT * FROM {table} WHERE {col} > 0 ORDER BY {col} DESC",
    },
    SqlTemplate {
        name: "Filter with LIKE",
        description: "Pattern matching",
        category: SqlTemplateCategory::Filter,
        pattern: "SELECT * FROM {table} WHERE {col} LIKE '%pattern%'",
    },
    SqlTemplate {
        name: "Null check",
        description: "Find null values",
        category: SqlTemplateCategory::Filter,
        pattern: "SELECT * FROM {table} WHERE {col} IS NULL",
    },
    // Join
    SqlTemplate {
        name: "Inner join",
        description: "Join matching rows from two tables",
        category: SqlTemplateCategory::Join,
        pattern: "SELECT a.*, b.* FROM {table} a JOIN {table2} b ON a.{col} = b.{col}",
    },
    SqlTemplate {
        name: "Left join",
        description: "All rows from left, matching from right",
        category: SqlTemplateCategory::Join,
        pattern: "SELECT a.*, b.* FROM {table} a LEFT JOIN {table2} b ON a.{col} = b.{col}",
    },
];

/// Expand a template pattern by substituting placeholders with actual values.
///
/// Placeholders: `{table}`, `{table2}`, `{col}`, `{col2}`, `{columns}`
pub fn expand_sql_template(request: SqlTemplateExpansion<'_>) -> String {
    debug_assert!(request.pattern.is_char_boundary(request.pattern.len()));
    debug_assert!(request
        .table_name
        .is_char_boundary(request.table_name.len()));

    let col = request
        .columns
        .first()
        .map(|s| s.as_str())
        .unwrap_or("column1");
    let col2 = request
        .columns
        .get(1)
        .map(|s| s.as_str())
        .unwrap_or("column2");
    let columns_str = if request.columns.is_empty() {
        "*".to_string()
    } else {
        request
            .columns
            .iter()
            .take(TEMPLATE_COLUMN_COUNT_MAX)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    };
    let table2 = request
        .additional_tables
        .first()
        .map(|s| s.as_str())
        .unwrap_or("other_table");

    request
        .pattern
        .replace("{table2}", table2)
        .replace("{table}", request.table_name)
        .replace("{columns}", &columns_str)
        .replace("{col2}", col2)
        .replace("{col}", col)
}

/// Parse the `additional_tables` JSON parameter into a list of table names.
///
/// Returns an empty vec on invalid JSON or empty string.
pub fn parse_additional_tables(json_str: &str) -> Vec<String> {
    if json_str.trim().is_empty() {
        return vec![];
    }
    match serde_json::from_str::<HashMap<String, String>>(json_str) {
        Ok(map) => map.keys().cloned().collect(),
        Err(_) => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_empty_query_fails() {
        let result = validate_sql_query("");
        assert!(!result.is_valid);
        assert!(result.error.is_some());
    }

    #[test]
    fn validate_whitespace_query_fails() {
        let result = validate_sql_query("   ");
        assert!(!result.is_valid);
    }

    #[test]
    fn validate_simple_select() {
        let result = validate_sql_query("SELECT * FROM input");
        assert!(result.is_valid, "error: {:?}", result.error);
        assert!(result.clauses_present.contains(&SqlClause::Select));
        assert!(result.clauses_present.contains(&SqlClause::From));
        assert_eq!(result.tables_referenced, vec!["input"]);
    }

    #[test]
    fn validate_select_with_where() {
        let result = validate_sql_query("SELECT name, age FROM input WHERE age > 25");
        assert!(result.is_valid);
        assert!(result.clauses_present.contains(&SqlClause::Where));
        assert_eq!(result.select_columns.len(), 2);
    }

    #[test]
    fn validate_group_by_query() {
        let result = validate_sql_query(
            "SELECT dept, COUNT(*) AS cnt FROM input GROUP BY dept HAVING COUNT(*) > 5",
        );
        assert!(result.is_valid);
        assert!(result.clauses_present.contains(&SqlClause::GroupBy));
        assert!(result.clauses_present.contains(&SqlClause::Having));
    }

    #[test]
    fn validate_syntax_error() {
        let result = validate_sql_query("SELEC * FROM input");
        assert!(!result.is_valid);
        assert!(result.error.is_some());
    }

    #[test]
    fn validate_non_select_rejected() {
        let result = validate_sql_query("INSERT INTO input VALUES (1, 2)");
        assert!(!result.is_valid);
        assert!(result.error.unwrap().contains("SELECT"));
    }

    #[test]
    fn validate_join_query() {
        let result =
            validate_sql_query("SELECT a.id, b.name FROM input a JOIN ref_data b ON a.id = b.id");
        assert!(result.is_valid);
        assert!(result.clauses_present.contains(&SqlClause::Join));
        assert!(result.tables_referenced.len() >= 2);
    }

    #[test]
    fn validate_order_by_and_limit() {
        let result = validate_sql_query("SELECT * FROM input ORDER BY age DESC LIMIT 10");
        assert!(result.is_valid);
        assert!(result.clauses_present.contains(&SqlClause::OrderBy));
        assert!(result.clauses_present.contains(&SqlClause::Limit));
    }

    // Context detection tests
    #[test]
    fn context_empty_input() {
        assert_eq!(detect_sql_context("", 0), SqlStatementContext::Empty);
    }

    #[test]
    fn context_after_select() {
        assert_eq!(
            detect_sql_context("SELECT ", 7),
            SqlStatementContext::SelectList
        );
    }

    #[test]
    fn context_after_from() {
        assert_eq!(
            detect_sql_context("SELECT * FROM ", 14),
            SqlStatementContext::FromClause
        );
    }

    #[test]
    fn context_after_where() {
        assert_eq!(
            detect_sql_context("SELECT * FROM input WHERE ", 26),
            SqlStatementContext::WhereClause
        );
    }

    #[test]
    fn context_after_group_by() {
        assert_eq!(
            detect_sql_context("SELECT * FROM input GROUP BY ", 29),
            SqlStatementContext::GroupByClause
        );
    }

    #[test]
    fn context_after_order_by() {
        assert_eq!(
            detect_sql_context("SELECT * FROM input ORDER BY ", 29),
            SqlStatementContext::OrderByClause
        );
    }

    // Completion tests
    #[test]
    fn completions_in_select_clause() {
        let cols = vec!["name".to_string(), "age".to_string()];
        let completions = generate_sql_completions("SELECT ", 7, &cols, "input", &[]);
        assert!(completions.iter().any(|c| c.text == "* "));
        assert!(completions.iter().any(|c| c.text == "name"));
        assert!(completions.iter().any(|c| c.text == "age"));
        assert!(completions.iter().any(|c| c.display == "COUNT()"));
    }

    #[test]
    fn completions_filtered_by_partial() {
        let cols = vec!["name".to_string(), "age".to_string()];
        let completions = generate_sql_completions("SELECT na", 9, &cols, "input", &[]);
        assert!(
            completions.iter().any(|c| c.text == "name"),
            "completions: {completions:?}"
        );
        assert!(
            !completions.iter().any(|c| c.text == "age"),
            "completions: {completions:?}"
        );
    }

    #[test]
    fn completions_in_from_clause() {
        let completions = generate_sql_completions(
            "SELECT * FROM ",
            14,
            &[],
            "input",
            &["ref_data".to_string()],
        );
        assert!(completions.iter().any(|c| c.display == "input"));
        assert!(completions.iter().any(|c| c.display == "ref_data"));
    }

    // Template tests
    #[test]
    fn expand_template_basic() {
        let result = expand_sql_template(SqlTemplateExpansion {
            pattern: "SELECT * FROM {table}",
            table_name: "input",
            columns: &["name".to_string()],
            additional_tables: &[],
        });
        assert_eq!(result, "SELECT * FROM input");
    }

    #[test]
    fn expand_template_with_columns() {
        let result = expand_sql_template(SqlTemplateExpansion {
            pattern: "SELECT {col}, COUNT(*) FROM {table} GROUP BY {col}",
            table_name: "data",
            columns: &["dept".to_string(), "salary".to_string()],
            additional_tables: &[],
        });
        assert_eq!(result, "SELECT dept, COUNT(*) FROM data GROUP BY dept");
    }

    #[test]
    fn expand_template_join() {
        let result = expand_sql_template(SqlTemplateExpansion {
            pattern: "SELECT a.* FROM {table} a JOIN {table2} b ON a.{col} = b.{col}",
            table_name: "input",
            columns: &["id".to_string()],
            additional_tables: &["lookup".to_string()],
        });
        assert!(result.contains("input"));
        assert!(result.contains("lookup"));
        assert!(result.contains("a.id = b.id"));
    }

    #[test]
    fn parse_additional_tables_valid() {
        let result = parse_additional_tables(r#"{"ref_data": "node_1", "lookup": "node_2"}"#);
        assert_eq!(result.len(), 2);
        assert!(result.contains(&"ref_data".to_string()));
    }

    #[test]
    fn parse_additional_tables_empty() {
        assert!(parse_additional_tables("").is_empty());
        assert!(parse_additional_tables("invalid json").is_empty());
    }

    #[test]
    fn clauses_from_text_partial_query() {
        let clauses = extract_clauses_from_text("SELECT name FROM input WHERE");
        assert!(clauses.contains(&SqlClause::Select));
        assert!(clauses.contains(&SqlClause::From));
        assert!(clauses.contains(&SqlClause::Where));
    }

    #[test]
    fn simplify_error_strips_prefix() {
        let result =
            simplify_parse_error("sql parser error: Expected end of statement, found: blah");
        assert!(result.starts_with("Expected"));
    }
}
