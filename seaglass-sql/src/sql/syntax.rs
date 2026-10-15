//! Seaglass SQL dialect configuration for sqlparser.
//!
//! # FCIS: Functional Core
//!
//! Pure dialect definition — configures which SQL syntax features
//! sqlparser accepts. Uses GenericDialect as the base, which supports
//! PostgreSQL-style regex operator (~) needed for MATCHES.

/// Seaglass dialect — wraps GenericDialect.
///
/// GenericDialect is the most permissive sqlparser dialect, supporting:
/// - `~` regex operator (PostgreSQL) — used for MATCHES normalization
/// - `BETWEEN`, `IN`, `LIKE`, `IS NULL`, `CASE WHEN`
/// - Window functions, aggregates
/// - Quoted identifiers with double quotes
///
/// Custom Seaglass syntax (MATCHES, ==, IN [...]) is normalized to
/// standard SQL *before* reaching the parser, so no custom dialect
/// implementation is needed.
pub type SeaglassDialect = sqlparser::dialect::GenericDialect;
