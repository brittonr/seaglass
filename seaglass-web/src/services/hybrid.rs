//! Hybrid Browser <-> Daemon Arrow IPC offload modules.

pub mod bridge;
pub mod mapping;
pub mod routing;
mod transport;
pub mod wire;

#[cfg(test)]
mod mappingtests;
#[cfg(test)]
mod tests;
