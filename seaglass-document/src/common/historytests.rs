//! Tests for UndoManager.

#[cfg(test)]
mod tests {

    /// Create a fake ChangeHash for testing (deterministic from a byte).
    fn fake_hash(byte: u8) -> automerge::ChangeHash {
        let mut bytes = [0u8; 32];
        bytes[0] = byte;
        automerge::ChangeHash(bytes)
    }

    fn fake_heads(byte: u8) -> Vec<automerge::ChangeHash> {
        vec![fake_hash(byte)]
    }

    fn fixed_now() -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .expect("valid timestamp")
            .with_timezone(&chrono::Utc)
    }

    #[test]
    fn new_manager_has_nothing_to_undo() {
        let mgr = crate::common::undo_manager::UndoManager::new(10);
        assert!(!mgr.can_undo());
        assert!(!mgr.can_redo());
        assert!(mgr.undo_description().is_none());
        assert!(mgr.redo_description().is_none());
    }

    #[test]
    fn save_checkpoint_enables_undo() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        mgr.save_checkpoint(fake_heads(1), "add node".to_string(), fixed_now());
        assert!(mgr.can_undo());
        assert!(!mgr.can_redo());
        assert_eq!(mgr.undo_description(), Some("add node"));
    }

    #[test]
    fn undo_returns_checkpoint_heads() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        mgr.save_checkpoint(fake_heads(1), "action A".to_string(), fixed_now());

        let checkpoint = mgr.undo(fake_heads(2)).expect("undo should work");
        assert_eq!(checkpoint.heads, fake_heads(1));
        assert_eq!(checkpoint.description, "action A");
    }

    #[test]
    fn undo_enables_redo() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        mgr.save_checkpoint(fake_heads(1), "action A".to_string(), fixed_now());
        let checkpoint = mgr
            .undo(fake_heads(2))
            .expect("undo should produce a checkpoint");

        assert_eq!(checkpoint.description, "action A");
        assert!(mgr.can_redo());
        assert!(
            !mgr.can_undo(),
            "undo stack should be empty after single undo"
        );
    }

    #[test]
    fn redo_returns_to_previous_state() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        mgr.save_checkpoint(fake_heads(1), "action A".to_string(), fixed_now());
        let undone = mgr
            .undo(fake_heads(2))
            .expect("undo should work before redo");
        assert_eq!(undone.description, "action A");

        let checkpoint = mgr.redo(fake_heads(1)).expect("redo should work");
        assert_eq!(checkpoint.heads, fake_heads(2));
    }

    #[test]
    fn undo_redo_sequence() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        // State: heads(0) → action A → heads(1) → action B → heads(2) → action C → heads(3)
        mgr.save_checkpoint(fake_heads(0), "action A".to_string(), fixed_now());
        mgr.save_checkpoint(fake_heads(1), "action B".to_string(), fixed_now());
        mgr.save_checkpoint(fake_heads(2), "action C".to_string(), fixed_now());

        // Current state is heads(3). Undo C → restore heads(2)
        let cp = mgr.undo(fake_heads(3)).expect("undo C");
        assert_eq!(cp.heads, fake_heads(2));
        assert_eq!(cp.description, "action C");

        // Undo B → restore heads(1)
        let cp = mgr.undo(fake_heads(2)).expect("undo B");
        assert_eq!(cp.heads, fake_heads(1));
        assert_eq!(cp.description, "action B");

        // Redo B → restore heads(2)
        let cp = mgr.redo(fake_heads(1)).expect("redo B");
        assert_eq!(cp.heads, fake_heads(2));

        // Redo C → restore heads(3)
        let cp = mgr.redo(fake_heads(2)).expect("redo C");
        assert_eq!(cp.heads, fake_heads(3));

        // No more redo
        assert!(!mgr.can_redo());
    }

    #[test]
    fn new_action_clears_redo_stack() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        mgr.save_checkpoint(fake_heads(0), "A".to_string(), fixed_now());
        mgr.save_checkpoint(fake_heads(1), "B".to_string(), fixed_now());

        // Undo B
        let checkpoint = mgr.undo(fake_heads(2)).expect("undo B should succeed");
        assert_eq!(checkpoint.description, "B");
        assert!(mgr.can_redo());

        // New action D clears redo
        mgr.save_checkpoint(fake_heads(3), "D".to_string(), fixed_now());
        assert!(!mgr.can_redo());
    }

    #[test]
    fn max_entries_evicts_oldest() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(3);
        mgr.save_checkpoint(fake_heads(1), "A".to_string(), fixed_now());
        mgr.save_checkpoint(fake_heads(2), "B".to_string(), fixed_now());
        mgr.save_checkpoint(fake_heads(3), "C".to_string(), fixed_now());
        // Stack full: [A, B, C]

        mgr.save_checkpoint(fake_heads(4), "D".to_string(), fixed_now());
        // A evicted: [B, C, D]

        // Undo D → C → B. Can't undo A (evicted).
        let cp = mgr.undo(fake_heads(5)).expect("undo D");
        assert_eq!(cp.description, "D");

        let cp = mgr.undo(fake_heads(4)).expect("undo C");
        assert_eq!(cp.description, "C");

        let cp = mgr.undo(fake_heads(3)).expect("undo B");
        assert_eq!(cp.description, "B");

        assert!(!mgr.can_undo(), "A was evicted");
    }

    #[test]
    fn clear_empties_both_stacks() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        mgr.save_checkpoint(fake_heads(1), "A".to_string(), fixed_now());
        let checkpoint = mgr.undo(fake_heads(2)).expect("undo A should succeed");
        assert_eq!(checkpoint.description, "A");
        assert!(mgr.can_redo());

        mgr.clear();
        assert!(!mgr.can_undo());
        assert!(!mgr.can_redo());
    }

    #[test]
    fn default_max_entries() {
        let mut mgr = crate::common::undo_manager::UndoManager::default();
        // Push 101 entries — oldest should be evicted
        for i in 0..101u8 {
            mgr.save_checkpoint(fake_heads(i), format!("action_{i}"), fixed_now());
        }
        // Should still have 100 undo entries (not 101)
        let mut count = 0;
        while mgr.can_undo() {
            let checkpoint = mgr
                .undo(fake_heads(200))
                .expect("undo should succeed while can_undo is true");
            assert!(checkpoint.description.starts_with("action_"));
            count += 1;
        }
        assert_eq!(count, 100);
    }

    #[test]
    fn undo_on_empty_returns_none() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        assert!(mgr.undo(fake_heads(1)).is_none());
    }

    #[test]
    fn redo_on_empty_returns_none() {
        let mut mgr = crate::common::undo_manager::UndoManager::new(10);
        assert!(mgr.redo(fake_heads(1)).is_none());
    }
}
