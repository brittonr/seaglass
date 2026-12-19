//! Internal implementation modules for the out-of-process provider host.

pub(crate) mod attest;
pub(crate) mod channel;
pub(crate) mod composite;
pub(crate) mod confinement;
mod dispatch;
mod framing;
mod handshake;
pub(crate) mod kernel;
mod memfd;
mod payload;
pub(crate) mod policy;
pub(crate) mod readpool;
pub(crate) mod recovery;
mod registry;
mod router;
pub(crate) mod single;
mod spawn;
pub(crate) mod staging;
mod stream;
mod sys;
pub(crate) mod verify;
