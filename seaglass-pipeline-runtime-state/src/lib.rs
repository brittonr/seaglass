#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Backend-neutral runtime state contracts for pipeline compatibility adapters.

/// Canonical owner label used in runtime-state diagnostics and evidence.
pub const NODE_RUNTIME_CACHE_STATE_OWNER: &str = "node runtime cache state";

/// Named hashes for one materialized cache observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheHashes {
    pub input_hash: u64,
    pub output_hash: u64,
}

/// Pure facts for runtime cache and dirty state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeRuntimeCacheState {
    is_dirty: bool,
    last_input_hash: Option<u64>,
    last_output_hash: Option<u64>,
}

impl NodeRuntimeCacheState {
    pub const fn new(
        is_dirty: bool,
        last_input_hash: Option<u64>,
        last_output_hash: Option<u64>,
    ) -> Self {
        Self {
            is_dirty,
            last_input_hash,
            last_output_hash,
        }
    }

    pub const fn clean(last_input_hash: Option<u64>, last_output_hash: Option<u64>) -> Self {
        Self::new(false, last_input_hash, last_output_hash)
    }

    pub const fn dirty(last_input_hash: Option<u64>, last_output_hash: Option<u64>) -> Self {
        Self::new(true, last_input_hash, last_output_hash)
    }

    pub const fn cached(hashes: CacheHashes) -> Self {
        Self::clean(Some(hashes.input_hash), Some(hashes.output_hash))
    }

    pub const fn deferred_clean() -> Self {
        Self::clean(None, None)
    }

    pub const fn is_dirty(self) -> bool {
        self.is_dirty
    }

    pub const fn last_input_hash(self) -> Option<u64> {
        self.last_input_hash
    }

    pub const fn last_output_hash(self) -> Option<u64> {
        self.last_output_hash
    }

    /// Validate that these facts can be attached to one durable node identity.
    pub fn validate_apply(self, node_id: &str) -> Result<Self, NodeRuntimeStateError> {
        debug_assert!(!node_id.contains('\0'));
        debug_assert!(node_id.trim().len() <= node_id.len());
        validate_node_id(node_id)?;
        Ok(self)
    }

    /// Validate that these facts are complete enough for cache replay.
    pub fn validate_cache_replay(self, node_id: &str) -> Result<Self, NodeRuntimeStateError> {
        debug_assert!(!node_id.contains('\0'));
        debug_assert!(node_id.trim().len() <= node_id.len());
        validate_node_id(node_id)?;
        if self.is_dirty {
            return Err(NodeRuntimeStateError::DirtyCacheReplay {
                node_id: node_id.to_string(),
            });
        }
        if self.last_input_hash.is_none() {
            return Err(NodeRuntimeStateError::MissingInputHash {
                node_id: node_id.to_string(),
            });
        }
        if self.last_output_hash.is_none() {
            return Err(NodeRuntimeStateError::MissingOutputHash {
                node_id: node_id.to_string(),
            });
        }
        Ok(self)
    }
}

/// Runtime-state validation failures for cache compatibility adapters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeRuntimeStateError {
    MissingNodeId,
    DirtyCacheReplay { node_id: String },
    MissingInputHash { node_id: String },
    MissingOutputHash { node_id: String },
}

impl core::fmt::Display for NodeRuntimeStateError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each runtime-state failure requires an explicit stable diagnostic"
        )
    )]
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingNodeId => {
                formatter.write_str("node runtime cache state requires a non-empty durable node id")
            }
            Self::DirtyCacheReplay { node_id } => write!(
                formatter,
                "node runtime cache state for '{node_id}' cannot replay cache while dirty"
            ),
            Self::MissingInputHash { node_id } => write!(
                formatter,
                "node runtime cache state for '{node_id}' is missing input hash"
            ),
            Self::MissingOutputHash { node_id } => write!(
                formatter,
                "node runtime cache state for '{node_id}' is missing output hash"
            ),
        }
    }
}

impl std::error::Error for NodeRuntimeStateError {}

fn validate_node_id(node_id: &str) -> Result<(), NodeRuntimeStateError> {
    if node_id.trim().is_empty() {
        return Err(NodeRuntimeStateError::MissingNodeId);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE_ID: &str = "node-a";
    const INPUT_HASH: u64 = 11;
    const OUTPUT_HASH: u64 = 19;

    #[test]
    fn cached_state_is_clean_with_hashes() -> Result<(), NodeRuntimeStateError> {
        let state = NodeRuntimeCacheState::cached(CacheHashes {
            input_hash: INPUT_HASH,
            output_hash: OUTPUT_HASH,
        });

        assert!(!state.is_dirty());
        assert_eq!(state.last_input_hash(), Some(INPUT_HASH));
        assert_eq!(state.last_output_hash(), Some(OUTPUT_HASH));
        state.validate_cache_replay(NODE_ID)?;
        Ok(())
    }

    #[test]
    fn cache_replay_rejects_dirty_and_missing_hashes() {
        let dirty = NodeRuntimeCacheState::dirty(Some(INPUT_HASH), Some(OUTPUT_HASH));
        let missing_input = NodeRuntimeCacheState::clean(None, Some(OUTPUT_HASH));
        let missing_output = NodeRuntimeCacheState::clean(Some(INPUT_HASH), None);

        assert!(matches!(
            dirty.validate_cache_replay(NODE_ID),
            Err(NodeRuntimeStateError::DirtyCacheReplay { .. })
        ));
        assert!(matches!(
            missing_input.validate_cache_replay(NODE_ID),
            Err(NodeRuntimeStateError::MissingInputHash { .. })
        ));
        assert!(matches!(
            missing_output.validate_cache_replay(NODE_ID),
            Err(NodeRuntimeStateError::MissingOutputHash { .. })
        ));
    }

    #[test]
    fn runtime_state_requires_node_id() {
        let error = NodeRuntimeCacheState::cached(CacheHashes {
            input_hash: INPUT_HASH,
            output_hash: OUTPUT_HASH,
        })
            .validate_apply("")
            .expect_err("runtime state must require node identity");

        assert_eq!(error, NodeRuntimeStateError::MissingNodeId);
    }
}
