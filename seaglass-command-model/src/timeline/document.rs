use crate::state_access::DocumentUndoSupport;

impl super::CommandHistory {
    /// Undo using document-level undo (preferred path).
    ///
    /// Restores the Automerge document to the previous checkpoint.
    /// The command stack metadata is still moved to redo for display.
    pub fn undo_doc(&mut self, doc_undo: &mut dyn DocumentUndoSupport) -> crate::CommandResult {
        if self.is_executing {
            return Err(crate::CommandError::InvalidState(
                "Cannot undo while command is executing".to_string(),
            ));
        }

        let hist = self
            .undo_stack
            .pop_back()
            .ok_or(crate::CommandError::InvalidState(
                "Nothing to undo".to_string(),
            ))?;

        match doc_undo.undo() {
            Ok(true) => {
                self.redo_stack.push_back(hist);
                Ok(())
            }
            Ok(false) => {
                self.undo_stack.push_back(hist);
                Err(crate::CommandError::UndoFailed(
                    "Document undo had no checkpoint".to_string(),
                ))
            }
            Err(error) => {
                self.undo_stack.push_back(hist);
                Err(crate::CommandError::UndoFailed(error.to_string()))
            }
        }
    }

    /// Redo using document-level undo (preferred path).
    pub fn redo_doc(&mut self, doc_undo: &mut dyn DocumentUndoSupport) -> crate::CommandResult {
        if self.is_executing {
            return Err(crate::CommandError::InvalidState(
                "Cannot redo while command is executing".to_string(),
            ));
        }

        let hist = self
            .redo_stack
            .pop_back()
            .ok_or(crate::CommandError::InvalidState(
                "Nothing to redo".to_string(),
            ))?;

        match doc_undo.redo() {
            Ok(true) => {
                self.undo_stack.push_back(hist);
                Ok(())
            }
            Ok(false) => {
                self.redo_stack.push_back(hist);
                Err(crate::CommandError::UndoFailed(
                    "Document redo had no checkpoint".to_string(),
                ))
            }
            Err(error) => {
                self.redo_stack.push_back(hist);
                Err(crate::CommandError::UndoFailed(error.to_string()))
            }
        }
    }
}
