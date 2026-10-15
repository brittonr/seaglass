//! Deterministic checkpoint stack policy.

pub const DEFAULT_MAX_DOCUMENT_UNDO_STACK_BYTES: u64 = 67_108_864;
const MAX_UNDO_ENTRIES: u32 = 100;

/// Budgets applied independently to undo and redo checkpoint stacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentUndoBudget {
    pub max_entries: u32,
    pub max_stack_bytes: u64,
}

impl DocumentUndoBudget {
    pub(crate) const fn validate(self) -> Result<Self, StackError> {
        if self.max_entries == 0 || self.max_stack_bytes == 0 {
            return Err(StackError::ZeroBudget);
        }
        Ok(self)
    }
}

impl Default for DocumentUndoBudget {
    fn default() -> Self {
        Self {
            max_entries: MAX_UNDO_ENTRIES,
            max_stack_bytes: DEFAULT_MAX_DOCUMENT_UNDO_STACK_BYTES,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Checkpoint {
    pub(crate) bytes: Vec<u8>,
    pub(crate) description: String,
}

impl Checkpoint {
    pub(crate) fn byte_len(&self) -> Result<u64, StackError> {
        u64::try_from(self.bytes.len()).map_err(|_| StackError::LengthOverflow)
    }
}

#[derive(Debug, Default)]
pub(crate) struct CheckpointStack {
    entries: Vec<Checkpoint>,
}

impl CheckpointStack {
    pub(crate) fn from_entries(entries: Vec<Checkpoint>) -> Self {
        Self { entries }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn last(&self) -> Option<&Checkpoint> {
        self.entries.last()
    }

    pub(crate) fn pop(&mut self) -> Option<Checkpoint> {
        self.entries.pop()
    }

    pub(crate) fn push(
        &mut self,
        checkpoint: Checkpoint,
        budget: DocumentUndoBudget,
    ) -> Result<(), StackError> {
        debug_assert!(budget.max_entries > 0);
        debug_assert!(budget.max_stack_bytes > 0);
        let checkpoint_bytes = checkpoint.byte_len()?;
        if checkpoint_bytes > budget.max_stack_bytes {
            return Err(StackError::CheckpointOversized {
                checkpoint_bytes,
                maximum_bytes: budget.max_stack_bytes,
            });
        }

        self.entries.push(checkpoint);
        let max_entries =
            usize::try_from(budget.max_entries).map_err(|_| StackError::EntryLimitOverflow)?;
        while self.entries.len() > max_entries {
            self.entries.remove(0);
        }
        while self.total_bytes()? > budget.max_stack_bytes {
            self.entries.remove(0);
        }
        Ok(())
    }

    pub(crate) fn total_bytes(&self) -> Result<u64, StackError> {
        self.entries.iter().try_fold(0_u64, |total, checkpoint| {
            total
                .checked_add(checkpoint.byte_len()?)
                .ok_or(StackError::LengthOverflow)
        })
    }

    #[cfg(test)]
    pub(crate) fn entries(&self) -> &[Checkpoint] {
        &self.entries
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum StackError {
    #[error("checkpoint budget must be non-zero")]
    ZeroBudget,
    #[error("checkpoint length exceeds the portable byte-count range")]
    LengthOverflow,
    #[error("checkpoint entry limit does not fit this platform")]
    EntryLimitOverflow,
    #[error("checkpoint exceeds byte budget: {checkpoint_bytes} > {maximum_bytes}")]
    CheckpointOversized {
        checkpoint_bytes: u64,
        maximum_bytes: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_STACK_BYTES: u64 = 10;
    const TEST_ENTRY_BYTES: usize = 4;

    fn checkpoint(description: &str) -> Checkpoint {
        Checkpoint {
            bytes: vec![0; TEST_ENTRY_BYTES],
            description: description.to_string(),
        }
    }

    #[test]
    fn stack_prunes_oldest_checkpoint_by_byte_budget() -> Result<(), StackError> {
        let budget = DocumentUndoBudget {
            max_entries: 10,
            max_stack_bytes: TEST_STACK_BYTES,
        };
        let mut stack = CheckpointStack::default();
        stack.push(checkpoint("oldest"), budget)?;
        stack.push(checkpoint("middle"), budget)?;
        stack.push(checkpoint("newest"), budget)?;

        assert_eq!(stack.entries().len(), 2);
        assert_eq!(stack.entries()[0].description, "middle");
        assert_eq!(stack.entries()[1].description, "newest");
        assert_eq!(stack.total_bytes()?, 8);
        Ok(())
    }

    #[test]
    fn stack_rejects_oversized_checkpoint_without_mutation() -> Result<(), StackError> {
        let budget = DocumentUndoBudget {
            max_entries: 2,
            max_stack_bytes: TEST_STACK_BYTES,
        };
        let mut stack = CheckpointStack::default();
        stack.push(checkpoint("kept"), budget)?;
        let oversized = Checkpoint {
            bytes: vec![0; usize::try_from(TEST_STACK_BYTES + 1).expect("test size should fit")],
            description: "rejected".to_string(),
        };

        assert!(matches!(
            stack.push(oversized, budget),
            Err(StackError::CheckpointOversized { .. })
        ));
        assert_eq!(stack.entries().len(), 1);
        assert_eq!(stack.entries()[0].description, "kept");
        Ok(())
    }

    #[test]
    fn zero_budget_is_rejected() {
        let budget = DocumentUndoBudget {
            max_entries: 0,
            max_stack_bytes: TEST_STACK_BYTES,
        };

        assert_eq!(budget.validate(), Err(StackError::ZeroBudget));
    }
}
