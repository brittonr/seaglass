//! Generic undo/redo manager using Automerge heads snapshots.
//!
//! Works with any document type. Tracks checkpoint heads — the caller
//! is responsible for calling `doc.fork_at()` with the returned heads.

/// Default maximum undo history depth.
const DEFAULT_MAX_ENTRIES: u32 = 100;
/// Maximum undo entries to preallocate up front.
const MAX_PREALLOC_UNDO_ENTRIES: u32 = 64;
/// Matching `usize` capacity for the bounded preallocation constant.
const MAX_PREALLOC_UNDO_CAPACITY: usize = 64;
/// Fixed redo preallocation depth.
const REDO_PREALLOC_CAPACITY: usize = 16;

/// A saved undo checkpoint.
#[derive(Debug, Clone)]
pub struct UndoCheckpoint {
    /// Document heads at the time of the checkpoint.
    pub heads: Vec<automerge::ChangeHash>,
    /// Human-readable description of the action.
    pub description: String,
    /// When the checkpoint was saved.
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// Generic undo/redo manager.
///
/// Stores checkpoint heads, not full document snapshots. The caller forks
/// the `AutoCommit` at the returned heads to perform undo/redo.
#[derive(Debug)]
pub struct UndoManager {
    undo_stack: Vec<UndoCheckpoint>,
    redo_stack: Vec<UndoCheckpoint>,
    max_entries: u32,
}

impl UndoManager {
    /// Create with configurable max history depth.
    pub fn new(max_entries: u32) -> Self {
        Self {
            undo_stack: Vec::with_capacity(initial_undo_capacity(max_entries)),
            redo_stack: Vec::with_capacity(REDO_PREALLOC_CAPACITY),
            max_entries,
        }
    }

    /// Save current document heads as an undo checkpoint.
    /// Clears the redo stack.
    pub fn save_checkpoint(
        &mut self,
        heads: Vec<automerge::ChangeHash>,
        description: String,
        now_utc: chrono::DateTime<chrono::Utc>,
    ) {
        self.redo_stack.clear();

        let should_evict_oldest = match u32::try_from(self.undo_stack.len()) {
            Ok(undo_entries) => undo_entries >= self.max_entries,
            Err(_) => true,
        };
        if should_evict_oldest {
            self.undo_stack.remove(0);
        }

        self.undo_stack.push(UndoCheckpoint {
            heads,
            description,
            timestamp: now_utc,
        });
    }

    /// Pop the last undo checkpoint.
    /// Pushes `current_heads` onto the redo stack so redo can restore them.
    /// Returns the checkpoint to fork at, or `None` if nothing to undo.
    pub fn undo(&mut self, current_heads: Vec<automerge::ChangeHash>) -> Option<UndoCheckpoint> {
        let checkpoint = self.undo_stack.pop()?;

        self.redo_stack.push(UndoCheckpoint {
            heads: current_heads,
            description: checkpoint.description.clone(),
            timestamp: checkpoint.timestamp,
        });

        Some(checkpoint)
    }

    /// Pop the last redo checkpoint.
    /// Pushes `current_heads` onto the undo stack so undo can restore them.
    /// Returns the checkpoint to fork at, or `None` if nothing to redo.
    pub fn redo(&mut self, current_heads: Vec<automerge::ChangeHash>) -> Option<UndoCheckpoint> {
        let checkpoint = self.redo_stack.pop()?;

        self.undo_stack.push(UndoCheckpoint {
            heads: current_heads,
            description: checkpoint.description.clone(),
            timestamp: checkpoint.timestamp,
        });

        Some(checkpoint)
    }

    /// Whether undo is available.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Whether redo is available.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Description of the next undo operation.
    pub fn undo_description(&self) -> Option<&str> {
        self.undo_stack.last().map(|c| c.description.as_str())
    }

    /// Description of the next redo operation.
    pub fn redo_description(&self) -> Option<&str> {
        self.redo_stack.last().map(|c| c.description.as_str())
    }

    /// Clear all history.
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}

impl Default for UndoManager {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_ENTRIES)
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn initial_undo_capacity(max_entries: u32) -> usize {
    let bounded_entries = max_entries.min(MAX_PREALLOC_UNDO_ENTRIES);
    match u8::try_from(bounded_entries) {
        Ok(capacity) => usize::from(capacity),
        Err(_) => MAX_PREALLOC_UNDO_CAPACITY,
    }
}
