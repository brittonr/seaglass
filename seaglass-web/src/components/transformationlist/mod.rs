//! Transformation list component modules.
//!
//! The public surface remains `TransformationList`; implementation details are
//! grouped by shell responsibility to keep root module fan-out small.

mod action;
mod columns;
mod content;
mod controls;
mod helpers;
mod list;
mod main;

pub use main::TransformationList;
