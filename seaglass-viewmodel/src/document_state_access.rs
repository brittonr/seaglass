//! Compatibility exports for the outward document state adapter.
//!
//! New code should import these types from `seaglass-document-state-adapter`.

pub use seaglass_document_state_adapter::{
    DocumentStateAccess, DocumentStateAccessError, DocumentUndoBudget,
    DEFAULT_MAX_DOCUMENT_UNDO_STACK_BYTES,
};
