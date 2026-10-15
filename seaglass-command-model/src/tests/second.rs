#[test]
fn command_history_stores_command_facts_and_returns_compat_timeline() {
    let command = ActionCommand::new("moved", seaglass_ui_model::history::HistoryActionType::NodeMoved);
    assert_eq!(
        CommandMetadata::command_action_kind(&command),
        history::CommandActionKind::NodeMoved
    );
    let facts = history::CommandEntryFacts::new(&command);
    assert_eq!(facts.action_kind, history::CommandActionKind::NodeMoved);
    assert_eq!(
        facts.to_compat_entry().action_type,
        seaglass_ui_model::history::HistoryActionType::NodeMoved
    );

    let mut state = DirectStateAccess::new(seaglass_types::pipeline::Pipeline::new());
    let mut history = history::CommandHistory::new();
    history
        .execute_command(Box::new(command), &mut state)
        .expect("action command should execute");

    let timeline = history.get_timeline();
    assert_eq!(timeline.len(), 1);
    assert_eq!(timeline[0].action_type, seaglass_ui_model::history::HistoryActionType::NodeMoved);
}

#[test]
fn failed_command_execution_restores_snapshot_and_history() {
    let mut pipeline = seaglass_types::pipeline::Pipeline::new();
    pipeline.metadata.description = "before".to_string();
    let mut state = DirectStateAccess::new(pipeline);
    let mut history = history::CommandHistory::new();

    let result = history.execute_command(Box::new(FailingCommand::new("partial")), &mut state);

    assert!(matches!(result, Err(CommandError::ExecutionFailed(_))));
    assert_eq!(state.read().metadata.description, "before");
    assert!(!history.state().can_undo);
    assert_eq!(history.state().history_size, 0);
}

#[test]
fn key_owner_module_preserves_shortcut_logic_export() {
    let shortcuts = keys::default_shortcuts();
    let input = keys::ShortcutInput {
        key: "z",
        ctrl: true,
        shift: false,
        alt: false,
    };

    assert_eq!(
        keys::resolve_shortcut(input, &shortcuts),
        shortcut_logic::resolve_shortcut(input, &shortcuts)
    );
    assert_eq!(
        keys::resolve_shortcut(input, &shortcuts),
        Some(keys::ShortcutAction::Undo)
    );
}

#[test]
fn key_owner_module_rejects_missing_required_modifier() {
    let shortcuts = keys::default_shortcuts();
    let input = keys::ShortcutInput {
        key: "z",
        ctrl: false,
        shift: false,
        alt: false,
    };

    assert_eq!(keys::resolve_shortcut(input, &shortcuts), None);
}
