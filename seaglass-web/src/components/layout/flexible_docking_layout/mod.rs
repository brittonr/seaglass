//! Flexible docking layout module
//!
//! This module provides a customizable docking layout system with:
//! - Zone-based panel organization
//! - Split handles for resizing
//! - Drag and drop panel reordering
//! - Menu bar integration
//!
//! ## Architecture
//!
//! The module is split into focused submodules:
//! - `viewport`: Platform-specific viewport dimension handling
//! - `menu`: Menu bar and dropdown components
//! - `zones`: Zone rendering and content mapping
//! - `split_handle`: Split resize handle component
//! - `events`: Event handler factories
//! - `types`: Shared types and state structs

pub mod events;
pub mod menu;
pub mod split_handle;
pub mod types;
pub mod viewport;
pub mod zones;

// Re-export the main component

// Re-export types for external use
