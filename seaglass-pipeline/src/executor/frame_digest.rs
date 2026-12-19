//! Per-execution memo for full-frame content digests.
//!
//! One execution digests the same shared frame at several sites: eager input
//! hashes, node output hashes, cache provenance, and the execution receipt.
//! A shared frame cannot change while another owner holds it, so the digest of
//! one allocation is stable for as long as the memo keeps that allocation alive.

use std::cell::RefCell;
use std::collections::HashMap;

use polars::prelude::DataFrame;
use seaglass_content_identity::{legacy_u64_from_digest, DomainSeparatedFingerprint};
use seaglass_dataframe_model::shared_df::SharedDataFrame;

use crate::node_comparison::{dataframe_content_digest, DataFrameDigestError};

type FrameDigest = Result<DomainSeparatedFingerprint, DataFrameDigestError>;

struct MemoEntry {
    /// Keeps the allocation alive so its address cannot be reused by another
    /// frame while the digest stays memoized.
    _frame: SharedDataFrame,
    digest: FrameDigest,
}

/// Memoizes [`dataframe_content_digest`] per shared frame allocation for one execution.
///
/// The memo retains every frame it digests until it is dropped, so create one
/// per execution (or per streaming chunk) and drop it with that execution.
/// It is single-threaded by design: only the orchestrator thread digests frames.
#[derive(Default)]
pub struct FrameDigestMemo {
    entries: RefCell<HashMap<*const DataFrame, MemoEntry>>,
}

impl FrameDigestMemo {
    /// Create an empty memo for one execution.
    pub fn new() -> Self {
        Self::default()
    }

    /// Full-width content digest, byte-identical to [`dataframe_content_digest`].
    pub fn digest(
        &self,
        frame: &SharedDataFrame,
    ) -> Result<DomainSeparatedFingerprint, DataFrameDigestError> {
        let key = SharedDataFrame::as_ptr(frame);
        let cached = self
            .entries
            .borrow()
            .get(&key)
            .map(|entry| entry.digest.clone());
        if let Some(digest) = cached {
            return digest;
        }

        let digest = dataframe_content_digest(frame.as_ref());
        let previous = self.entries.borrow_mut().insert(
            key,
            MemoEntry {
                _frame: SharedDataFrame::clone(frame),
                digest: digest.clone(),
            },
        );
        debug_assert!(
            previous.is_none(),
            "a memoized frame allocation must not be digested twice"
        );
        digest
    }

    /// Legacy `u64` cache hint. Unhashable frames must not receive a cache key.
    pub fn cache_hash(&self, frame: &SharedDataFrame) -> Result<u64, DataFrameDigestError> {
        let digest = self.digest(frame)?;
        legacy_u64_from_digest(&digest)
            .map_err(|source| DataFrameDigestError::LegacyHint { source })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node_comparison::try_hash_dataframe;
    use polars::prelude::*;
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

    #[test]
    fn memoized_digests_match_direct_digests_for_each_frame() {
        let first = df!("value" => [1_i64, 2_i64]).unwrap().into_shared();
        let second = df!("value" => [3_i64]).unwrap().into_shared();
        let memo = FrameDigestMemo::new();

        for _ in 0..2 {
            assert_eq!(
                memo.digest(&first),
                dataframe_content_digest(first.as_ref())
            );
            assert_eq!(
                memo.digest(&second),
                dataframe_content_digest(second.as_ref())
            );
            assert_eq!(memo.cache_hash(&first), try_hash_dataframe(first.as_ref()));
            assert_eq!(
                memo.cache_hash(&second),
                try_hash_dataframe(second.as_ref())
            );
        }
        assert_ne!(memo.cache_hash(&first), memo.cache_hash(&second));
    }
}
