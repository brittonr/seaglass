//! Validation editor module
//!
//! This module provides a clean separation of concerns for validation rule management:
//! - Models for validation rules and types
//! - Editor component for managing validation rules
//! - Dialog components for adding/editing rules
//! - Import/export functionality
//! - Save service for persisting changes

pub mod editor;
pub mod import_dialog;
pub mod rule_dialog;
pub mod rule_item;
pub mod ui_helpers;
pub mod where_clause_editor;

// Re-export commonly used types and components
