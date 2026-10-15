//! Type definitions for SQL autocomplete
//!
//! Pure types used by the autocomplete engine — no framework dependencies.

/// SQL context state for determining what kind of suggestions to show
#[derive(Debug, Clone, PartialEq)]
pub enum SqlContext {
    /// Start of expression or after operator
    ExpectingColumn,
    /// After column name
    ExpectingOperator,
    /// After comparison operator
    ExpectingValue,
    /// After complete condition
    ExpectingLogicalOperator,
    /// Inside quoted string
    InString(char),
    /// Inside IN [...] array
    InArray,
}

/// A single autocomplete suggestion
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub text: String,
    pub display: String,
    pub description: String,
    pub suggestion_type: SuggestionType,
}

/// Type of suggestion for styling and categorization
#[derive(Debug, Clone, PartialEq)]
pub enum SuggestionType {
    Column,
    ComparisonOperator,
    LogicalOperator,
    Keyword,
    Function,
    Value,
}

/// Backend-neutral facts for autocomplete suggestion generation.
#[derive(Debug, Clone, Copy)]
pub struct AutocompleteRequest<'a> {
    pub context: &'a SqlContext,
    pub columns: &'a [String],
    pub input: &'a str,
    pub cursor_pos: u32,
}
