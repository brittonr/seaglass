//! Driver adapters — concrete implementations of `BrowserDriver`.

pub mod fake;
pub mod omp;
pub mod wire;

pub mod mock {
    pub use super::fake::*;
}
