//! SQL query editor component for the SqlQuery transformation.
//!
//! Provides a full SQL statement editor with:
//! - Context-aware autocomplete (columns, tables, keywords, functions)
//! - Real-time validation with clause badges
//! - Quick-insert SQL templates
//! - Column reference panel
//!
//! # FCIS: Imperative Shell
//!
//! Pure logic lives in `seaglass_viewmodel::display::sql_query_editor_logic`.
//! This module handles signals, events, and rendering.

mod editor;
mod templates;

pub use editor::SqlQueryEditor;
