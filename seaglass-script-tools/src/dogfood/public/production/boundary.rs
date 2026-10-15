#[path = "connector/scope.rs"]
mod connector_scope;
mod constants;
mod families;
mod loaded;
mod model;
mod paths;
mod profile;
mod readiness;
mod receipts;
mod runner;
mod sources;
mod util;

pub(crate) use constants::*;
pub(crate) use paths::*;
pub(crate) use util::*;

pub use model::{Error, Report, Result};

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    runner::check(repo_root)
}

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

#[cfg(test)]
#[path = "boundary/tests/mod.rs"]
mod tests;
