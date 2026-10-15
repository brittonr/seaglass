//! Framework-agnostic notification queue.
//!
//! Functional core: manages notification creation and ID generation
//! without depending on Dioxus signals. Frontends drain the queue
//! and render notifications in their own way.

use crate::numeric_casts::usize_to_u64;
use seaglass_ui_model::notifications::{DurationMs, Notification, NotificationLevel};

/// Framework-agnostic notification queue.
///
/// Accumulates notifications produced by commands and services.
/// The frontend drains pending notifications on each render cycle.
pub struct NotificationQueue {
    next_id: u32,
    pending: Vec<Notification>,
}

impl Default for NotificationQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl NotificationQueue {
    /// Create a new empty queue.
    pub fn new() -> Self {
        Self {
            next_id: 0,
            pending: Vec::new(),
        }
    }

    /// Add a notification with custom parameters.
    pub fn add(
        &mut self,
        message: String,
        level: NotificationLevel,
        duration: DurationMs,
    ) -> &Notification {
        let insert_index = self.pending.len();
        let notification = Notification::new(self.next_id, message, level, duration);
        self.next_id += 1;
        self.pending.push(notification);
        &self.pending[insert_index]
    }

    /// Add a success notification with default duration.
    pub fn add_success(&mut self, message: String) {
        let notification = Notification::success(self.next_id, message);
        self.next_id += 1;
        self.pending.push(notification);
    }

    /// Add an error notification with default duration.
    pub fn add_error(&mut self, message: String) {
        let notification = Notification::error(self.next_id, message);
        self.next_id += 1;
        self.pending.push(notification);
    }

    /// Add an info notification with default duration.
    pub fn add_info(&mut self, message: String) {
        let notification = Notification::info(self.next_id, message);
        self.next_id += 1;
        self.pending.push(notification);
    }

    /// Add a warning notification with default duration.
    pub fn add_warning(&mut self, message: String) {
        let notification = Notification::warning(self.next_id, message);
        self.next_id += 1;
        self.pending.push(notification);
    }

    /// Get a slice of pending notifications.
    pub fn pending(&self) -> &[Notification] {
        &self.pending
    }

    /// Drain all pending notifications.
    pub fn drain(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.pending)
    }

    /// Number of pending notifications.
    pub fn len(&self) -> u64 {
        usize_to_u64(self.pending.len(), "pending notification count")
    }

    /// Whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::NotificationQueue;
    use seaglass_ui_model::notifications::{DurationMs, NotificationLevel};

    const EMPTY_COUNT: u64 = 0;
    const FIRST_ID: u32 = 0;
    const SECOND_ID: u32 = 1;
    const THIRD_ID: u32 = 2;
    const FIRST_INDEX: usize = 0;
    const SECOND_INDEX: usize = 1;
    const THIRD_INDEX: usize = 2;
    const EXPECTED_HELPER_NOTIFICATION_COUNT: usize = 3;
    const SUCCESS_DURATION_MS: DurationMs = 3_000;
    const ERROR_DURATION_MS: DurationMs = 5_000;
    const WARNING_DURATION_MS: DurationMs = 4_000;
    const CUSTOM_DURATION_MS: DurationMs = 1_234;
    const SUCCESS_MESSAGE: &str = "saved";
    const ERROR_MESSAGE: &str = "failed";
    const WARNING_MESSAGE: &str = "careful";
    const CUSTOM_MESSAGE: &str = "custom";

    #[test]
    fn add_helpers_assign_monotonic_ids_and_default_metadata() {
        let mut queue = NotificationQueue::new();

        queue.add_success(SUCCESS_MESSAGE.to_string());
        queue.add_error(ERROR_MESSAGE.to_string());
        queue.add_warning(WARNING_MESSAGE.to_string());

        let pending = queue.pending();
        assert_eq!(pending.len(), EXPECTED_HELPER_NOTIFICATION_COUNT);
        assert_eq!(pending[FIRST_INDEX].id, FIRST_ID);
        assert_eq!(pending[FIRST_INDEX].message, SUCCESS_MESSAGE);
        assert_eq!(pending[FIRST_INDEX].level, NotificationLevel::Success);
        assert_eq!(pending[FIRST_INDEX].duration, SUCCESS_DURATION_MS);
        assert_eq!(pending[SECOND_INDEX].id, SECOND_ID);
        assert_eq!(pending[SECOND_INDEX].message, ERROR_MESSAGE);
        assert_eq!(pending[SECOND_INDEX].level, NotificationLevel::Error);
        assert_eq!(pending[SECOND_INDEX].duration, ERROR_DURATION_MS);
        assert_eq!(pending[THIRD_INDEX].id, THIRD_ID);
        assert_eq!(pending[THIRD_INDEX].message, WARNING_MESSAGE);
        assert_eq!(pending[THIRD_INDEX].level, NotificationLevel::Warning);
        assert_eq!(pending[THIRD_INDEX].duration, WARNING_DURATION_MS);
    }

    #[test]
    fn custom_add_returns_inserted_notification_and_preserves_duration() {
        let mut queue = NotificationQueue::new();

        let inserted = queue
            .add(
                CUSTOM_MESSAGE.to_string(),
                NotificationLevel::Info,
                CUSTOM_DURATION_MS,
            )
            .clone();

        assert_eq!(inserted.id, FIRST_ID);
        assert_eq!(inserted.message, CUSTOM_MESSAGE);
        assert_eq!(inserted.level, NotificationLevel::Info);
        assert_eq!(inserted.duration, CUSTOM_DURATION_MS);
        assert_eq!(queue.pending()[FIRST_INDEX], inserted);
    }

    #[test]
    fn draining_empty_queue_is_noop_boundary_case() {
        let mut queue = NotificationQueue::default();

        let drained = queue.drain();

        assert!(drained.is_empty());
        assert!(queue.is_empty());
        assert_eq!(queue.len(), EMPTY_COUNT);
    }

    #[test]
    fn drain_clears_pending_without_reusing_next_id() {
        let mut queue = NotificationQueue::new();
        queue.add_info(SUCCESS_MESSAGE.to_string());

        let drained = queue.drain();
        queue.add_info(CUSTOM_MESSAGE.to_string());

        assert_eq!(drained[FIRST_INDEX].id, FIRST_ID);
        assert_eq!(queue.pending()[FIRST_INDEX].id, SECOND_ID);
    }
}
