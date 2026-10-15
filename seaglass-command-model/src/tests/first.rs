#[test]
fn direct_state_access_round_trips_pipeline() {
    let mut state = DirectStateAccess::new(seaglass_types::pipeline::Pipeline::new());

    state.write().metadata.description = "changed".to_string();

    assert_eq!(state.read().metadata.description, "changed");
    assert_eq!(state.into_pipeline().metadata.description, "changed");
}

#[test]
fn state_snapshot_port_restores_direct_state() {
    let mut state = DirectStateAccess::new(seaglass_types::pipeline::Pipeline::new());
    state.write().metadata.description = "before".to_string();
    let snapshot = state.capture_snapshot();

    state.write().metadata.description = "after".to_string();
    state.restore_snapshot(&snapshot);

    assert_eq!(state.read().metadata.description, "before");
}

#[test]
fn command_history_execute_undo_redo_round_trips_state() {
    let mut state = DirectStateAccess::new(seaglass_types::pipeline::Pipeline::new());
    let mut history = history::CommandHistory::new();

    history
        .execute_command(Box::new(RenameCommand::new("after")), &mut state)
        .expect("rename command should execute");
    assert_eq!(state.read().metadata.description, "after");

    history
        .undo(&mut state)
        .expect("undo should restore snapshot");
    assert_ne!(state.read().metadata.description, "after");

    history
        .redo(&mut state)
        .expect("redo should replay command");
    assert_eq!(state.read().metadata.description, "after");
}

#[test]
fn empty_history_rejects_undo_and_redo() {
    let mut state = DirectStateAccess::empty();
    let mut history = history::CommandHistory::new();

    assert!(matches!(
        history.undo(&mut state),
        Err(CommandError::InvalidState(_))
    ));
    assert!(matches!(
        history.redo(&mut state),
        Err(CommandError::InvalidState(_))
    ));
}

#[test]
fn focused_capability_traits_delegate_to_command_adapter() {
    let mut state = DirectStateAccess::new(seaglass_types::pipeline::Pipeline::new());
    let mut command = RenameCommand::new("after");
    let other: Box<dyn Command> = Box::new(RenameCommand::new("other"));

    assert!(CommandDowncast::command_any(&command).is::<RenameCommand>());
    assert_eq!(
        CommandMetadata::command_description(&command),
        "rename to after"
    );
    assert_eq!(
        CommandMetadata::command_action_type(&command),
        seaglass_ui_model::history::HistoryActionType::Initial
    );
    assert_eq!(
        CommandAffectedEntity::command_affected_node_id(&command),
        None
    );
    assert!(CommandStateModification::command_modifies_state(&command));
    assert!(!CommandMerge::can_merge_command(&command, other.as_ref()));
    assert!(matches!(
        CommandUndo::undo_command(&mut command, &mut state),
        Err(CommandError::NotUndoable)
    ));
    CommandExecution::execute_command(&mut command, &mut state)
        .expect("focused execution trait should delegate");
    assert_eq!(state.read().metadata.description, "after");
}

#[test]
fn command_action_adapter_round_trips_all_ui_variants() {
    let cases = vec![
        (
            seaglass_ui_model::history::HistoryActionType::NodeAdded,
            history::CommandActionKind::NodeAdded,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::NodeRemoved,
            history::CommandActionKind::NodeRemoved,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::NodeModified,
            history::CommandActionKind::NodeModified,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::NodeMoved,
            history::CommandActionKind::NodeMoved,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::TransformationAdded,
            history::CommandActionKind::TransformationAdded,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::TransformationRemoved,
            history::CommandActionKind::TransformationRemoved,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::TransformationModified,
            history::CommandActionKind::TransformationModified,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::ConnectionCreated,
            history::CommandActionKind::ConnectionCreated,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::ConnectionRemoved,
            history::CommandActionKind::ConnectionRemoved,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::ValidationModified,
            history::CommandActionKind::ValidationModified,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::FileLoaded,
            history::CommandActionKind::FileLoaded,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::DataImported,
            history::CommandActionKind::DataImported,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::PipelineImported,
            history::CommandActionKind::PipelineImported,
        ),
        (
            seaglass_ui_model::history::HistoryActionType::Initial,
            history::CommandActionKind::Initial,
        ),
    ];

    for (ui_action, command_action) in cases {
        assert_eq!(
            history::CommandActionKind::from_ui_action_type(ui_action.clone()),
            command_action
        );
        assert_eq!(command_action.to_ui_action_type(), ui_action);
    }
}
