//! Transformation component modules
//!
//! This module contains all components related to transformation editing and display.
//! The main component has been modularized to improve maintainability and testability.

mod component;
mod event;
mod helpers;
mod parameter_editors;
mod ui;
pub mod validation;

// Re-export the main component
pub use component::TransformationComp;

// Re-export commonly used types
