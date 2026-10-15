//! SQL autocomplete engine
//!
//! Provides tokenization, context analysis, and suggestion generation
//! for SQL expressions. Framework-agnostic — no UI dependencies.

mod analysis;
mod completion;
mod cursor;
pub mod lexer;
pub mod types;

pub mod context {
    pub use super::analysis::*;
}

pub mod suggestions {
    pub use super::completion::*;
}

pub use analysis::parse_sql_context;
pub use completion::{
    apply_suggestion_to_input, filter_by_token, generate_suggestions,
    generate_suggestions_for_request, get_current_token, SuggestionApplication,
};
pub use lexer::{is_comparison_operator, is_quoted_string, is_valid_identifier, tokenize_sql};
pub use types::{AutocompleteRequest, SqlContext, Suggestion, SuggestionType};
