#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_types::shared_df::IntoSharedDataFrame;

const DONE_NOTIFICATION_ID: u32 = 7;
const SUCCESS_DURATION_MS: u64 = 3_000;
const ERROR_NOTIFICATION_ID: u32 = 9;
const ERROR_DURATION_MS: u64 = 5_000;

#[test]
fn notification_owner_import_uses_explicit_width_integers() {
    let notification = seaglass_ui_model::notifications::Notification::new(
        DONE_NOTIFICATION_ID,
        "done".to_string(),
        seaglass_ui_model::notifications::NotificationLevel::Success,
        SUCCESS_DURATION_MS,
    );
    assert_eq!(notification.id, DONE_NOTIFICATION_ID);
    assert_eq!(notification.duration, SUCCESS_DURATION_MS);
}

#[test]
fn notification_facade_preserves_non_success_defaults() {
    let notification = seaglass_types::notifications::Notification::error(
        ERROR_NOTIFICATION_ID,
        "failed".to_string(),
    );

    assert_eq!(notification.id, ERROR_NOTIFICATION_ID);
    assert_eq!(
        notification.level,
        seaglass_types::notifications::NotificationLevel::Error
    );
    assert_ne!(
        notification.level,
        seaglass_types::notifications::NotificationLevel::Success
    );
    assert_eq!(notification.duration, ERROR_DURATION_MS);
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Rust test harness entry points cannot be const functions"
    )
)]
#[test]
fn node_data_history_snapshots_store_explicit_width_counts() {
    let dataframe_result = polars::df!("value" => [1i64, 2, 3]);
    assert!(
        dataframe_result.is_ok(),
        "expected boundary dataframe fixture to build"
    );
    let dataframe = match dataframe_result {
        Ok(dataframe) => dataframe,
        Err(_) => return,
    };
    let mut node = seaglass_types::pipeline::Node::new(seaglass_types::pipeline::NodeId::try_from("n1").expect("valid fixture ID"), "Node 1");
    node.input_df = Some(dataframe.into_shared());

    let mut history =
        seaglass_types::pipeline::node_comparison::NodeDataHistory::new("n1".to_string());
    history.capture_snapshot(&node, std::time::SystemTime::UNIX_EPOCH);

    let snapshot = match history.versions.first() {
        Some(snapshot) => snapshot,
        None => return,
    };
    assert_eq!(snapshot.row_count, 3_u64);
    assert_eq!(snapshot.column_count, 1_u32);
}
