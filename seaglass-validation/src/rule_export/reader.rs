//! Import service for validation rules
//!
//! Functional core + imperative shell: pure rule deserialization/merge with file I/O operations.
#![allow(dead_code)]

#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

/// Service for importing validation rules
#[derive(Clone)]
pub struct ValidationRuleImportService {
    current_version: String,
}

#[path = "reader/archive.rs"]
mod archive;
#[path = "reader/core.rs"]
mod core;
#[path = "reader/io.rs"]
mod io;
#[path = "reader/merge.rs"]
mod merge;
#[path = "reader/parse.rs"]
mod parse;
#[path = "reader/result.rs"]
mod result;

impl Default for ValidationRuleImportService {
    fn default() -> Self {
        Self::new()
    }
}
