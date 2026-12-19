//! Automerge-backed implementation of command state and undo ports.

const INITIAL_UNDO_CAPACITY: usize = 64;
const INITIAL_REDO_CAPACITY: usize = 16;

/// Command state backed by a `ProjectDocument`.
pub struct DocumentStateAccess {
    document: seaglass_document::project::ProjectDocument,
    working_pipeline: seaglass_types::pipeline::Pipeline,
    snapshot: Option<seaglass_types::pipeline::Pipeline>,
    dirty: bool,
    undo_stack: crate::policy::CheckpointStack,
    redo_stack: crate::policy::CheckpointStack,
    undo_budget: crate::policy::DocumentUndoBudget,
}

impl DocumentStateAccess {
    /// Create from a project document and fail if it cannot materialize.
    pub fn new(
        document: seaglass_document::project::ProjectDocument,
    ) -> Result<Self, crate::failure::DocumentStateAccessError> {
        Self::with_undo_budget(document, crate::policy::DocumentUndoBudget::default())
    }

    /// Create with explicit undo and redo stack budgets.
    pub fn with_undo_budget(
        mut document: seaglass_document::project::ProjectDocument,
        undo_budget: crate::policy::DocumentUndoBudget,
    ) -> Result<Self, crate::failure::DocumentStateAccessError> {
        let undo_budget = undo_budget
            .validate()
            .map_err(crate::failure::invalid_budget_error)?;
        let working_pipeline = document
            .materialize()
            .map_err(
                |error| crate::failure::DocumentStateAccessError::Materialize {
                    reason: error.to_string(),
                },
            )?
            .pipeline
            .clone();
        Ok(Self {
            document,
            working_pipeline,
            snapshot: None,
            dirty: false,
            undo_stack: crate::policy::CheckpointStack::from_entries(Vec::with_capacity(
                INITIAL_UNDO_CAPACITY,
            )),
            redo_stack: crate::policy::CheckpointStack::from_entries(Vec::with_capacity(
                INITIAL_REDO_CAPACITY,
            )),
            undo_budget,
        })
    }

    /// Decode and materialize a saved document without an empty fallback.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, crate::failure::DocumentStateAccessError> {
        let document =
            seaglass_document::project::ProjectDocument::from_bytes(bytes).map_err(|error| {
                crate::failure::DocumentStateAccessError::Decode {
                    reason: error.to_string(),
                }
            })?;
        Self::new(document)
    }

    /// Create with a deterministic empty project document.
    pub fn empty() -> Result<Self, crate::failure::DocumentStateAccessError> {
        let document = seaglass_document::project::ProjectDocument::new().map_err(|error| {
            crate::failure::DocumentStateAccessError::Rehydrate {
                reason: error.to_string(),
            }
        })?;
        Self::new(document)
    }

    /// Build a document from an existing pipeline.
    pub fn from_pipeline(
        pipeline: seaglass_types::pipeline::Pipeline,
    ) -> Result<Self, crate::failure::DocumentStateAccessError> {
        let document = seaglass_document::project::ProjectDocument::try_from_pipeline(&pipeline)
            .map_err(
                |error| crate::failure::DocumentStateAccessError::Rehydrate {
                    reason: error.to_string(),
                },
            )?;
        Self::new(document)
    }

    pub fn document(&self) -> &seaglass_document::project::ProjectDocument {
        &self.document
    }

    pub fn document_mut(&mut self) -> &mut seaglass_document::project::ProjectDocument {
        &mut self.document
    }

    pub const fn undo_budget(&self) -> crate::policy::DocumentUndoBudget {
        self.undo_budget
    }

    /// Materialize the editor graph or return an explicit adapter error.
    pub fn editor_graph(
        &mut self,
    ) -> Result<&seaglass_types::pipeline::EditorGraph, crate::failure::DocumentStateAccessError>
    {
        self.document
            .materialize()
            .map(|project| &project.editor_graph)
            .map_err(
                |error| crate::failure::DocumentStateAccessError::Materialize {
                    reason: error.to_string(),
                },
            )
    }

    /// Apply the current working-copy diff without a hidden fallback.
    pub fn sync(&mut self) -> Result<(), crate::failure::DocumentStateAccessError> {
        if !self.dirty {
            return Ok(());
        }
        let before = self
            .snapshot
            .as_ref()
            .ok_or(crate::failure::DocumentStateAccessError::MissingSyncSnapshot)?;
        let changes = seaglass_document::common::diff::compute_diff(before, &self.working_pipeline);
        if !changes.is_empty() {
            self.document.apply_changes(&changes).map_err(|error| {
                crate::failure::DocumentStateAccessError::Apply {
                    reason: error.to_string(),
                }
            })?;
        }
        self.snapshot = None;
        self.dirty = false;
        Ok(())
    }

    /// Explicit shell-selected recovery that replaces the backing document.
    pub fn rehydrate(&mut self) -> Result<(), crate::failure::DocumentStateAccessError> {
        let document =
            seaglass_document::project::ProjectDocument::try_from_pipeline(&self.working_pipeline)
                .map_err(
                    |error| crate::failure::DocumentStateAccessError::Rehydrate {
                        reason: error.to_string(),
                    },
                )?;
        self.document = document;
        self.snapshot = None;
        self.dirty = false;
        Ok(())
    }

    pub fn into_document(
        mut self,
    ) -> Result<seaglass_document::project::ProjectDocument, crate::failure::DocumentStateAccessError>
    {
        self.sync()?;
        Ok(self.document)
    }

    pub fn into_pipeline(self) -> seaglass_types::pipeline::Pipeline {
        self.working_pipeline
    }

    fn restore(
        bytes: &[u8],
        operation: &'static str,
    ) -> Result<
        (
            seaglass_document::project::ProjectDocument,
            seaglass_types::pipeline::Pipeline,
        ),
        crate::failure::DocumentStateAccessError,
    > {
        let mut document =
            seaglass_document::project::ProjectDocument::from_bytes(bytes).map_err(|error| {
                crate::failure::DocumentStateAccessError::Restore {
                    operation,
                    reason: error.to_string(),
                }
            })?;
        let pipeline = document
            .materialize()
            .map_err(|error| crate::failure::DocumentStateAccessError::Restore {
                operation,
                reason: error.to_string(),
            })?
            .pipeline
            .clone();
        Ok((document, pipeline))
    }

    fn replace_from_checkpoint(
        &mut self,
        document: seaglass_document::project::ProjectDocument,
        pipeline: seaglass_types::pipeline::Pipeline,
    ) {
        self.document = document;
        self.working_pipeline = pipeline;
        self.snapshot = None;
        self.dirty = false;
    }
}

impl seaglass_command_model::StateAccess for DocumentStateAccess {
    fn read(&self) -> &seaglass_types::pipeline::Pipeline {
        &self.working_pipeline
    }

    fn write(&mut self) -> &mut seaglass_types::pipeline::Pipeline {
        if self.snapshot.is_none() {
            self.snapshot = Some(self.working_pipeline.clone());
        }
        self.dirty = true;
        &mut self.working_pipeline
    }
}

impl seaglass_command_model::DocumentUndoSupport for DocumentStateAccess {
    fn checkpoint(
        &mut self,
        description: &str,
    ) -> Result<(), seaglass_command_model::DocumentUndoError> {
        self.sync()
            .map_err(|error| crate::failure::undo_error("checkpoint", error))?;
        let checkpoint = crate::policy::Checkpoint {
            bytes: self.document.save(),
            description: description.to_string(),
        };
        self.undo_stack
            .push(checkpoint, self.undo_budget)
            .map_err(|error| crate::failure::checkpoint_error("undo", error))?;
        self.redo_stack.clear();
        Ok(())
    }

    fn undo(&mut self) -> Result<bool, seaglass_command_model::DocumentUndoError> {
        self.sync()
            .map_err(|error| crate::failure::undo_error("undo", error))?;
        let Some(checkpoint) = self.undo_stack.last() else {
            return Ok(false);
        };
        let (restored_document, restored_pipeline) = Self::restore(&checkpoint.bytes, "undo")
            .map_err(|error| crate::failure::undo_error("undo", error))?;
        let current = crate::policy::Checkpoint {
            bytes: self.document.save(),
            description: checkpoint.description.clone(),
        };
        self.redo_stack
            .push(current, self.undo_budget)
            .map_err(|error| crate::failure::checkpoint_error("redo", error))?;
        let removed = self.undo_stack.pop();
        debug_assert!(removed.is_some());
        self.replace_from_checkpoint(restored_document, restored_pipeline);
        Ok(true)
    }

    fn redo(&mut self) -> Result<bool, seaglass_command_model::DocumentUndoError> {
        self.sync()
            .map_err(|error| crate::failure::undo_error("redo", error))?;
        let Some(checkpoint) = self.redo_stack.last() else {
            return Ok(false);
        };
        let (restored_document, restored_pipeline) = Self::restore(&checkpoint.bytes, "redo")
            .map_err(|error| crate::failure::undo_error("redo", error))?;
        let current = crate::policy::Checkpoint {
            bytes: self.document.save(),
            description: checkpoint.description.clone(),
        };
        self.undo_stack
            .push(current, self.undo_budget)
            .map_err(|error| crate::failure::checkpoint_error("undo", error))?;
        let removed = self.redo_stack.pop();
        debug_assert!(removed.is_some());
        self.replace_from_checkpoint(restored_document, restored_pipeline);
        Ok(true)
    }

    fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

#[cfg(test)]
mod tests;
