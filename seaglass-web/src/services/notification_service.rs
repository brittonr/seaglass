//! Service for managing application notifications
//!
//! This service provides a clean interface for creating and managing notifications
//! without depending on UI implementation details. It follows the service layer
//! pattern and maintains architectural boundaries.

#![allow(dead_code)]
use dioxus::prelude::{Signal, WritableVecExt};
use seaglass_ui_model::notifications::{DurationMs, Notification, NotificationLevel};

/// Service for managing notifications across the application
///
/// This service is UI-agnostic and provides business logic for notification management.
/// UI components can use this service to display notifications in any format.
pub struct NotificationService {
    next_id: u32,
}

impl NotificationService {
    /// Create a new notification service
    pub fn new() -> Self {
        Self { next_id: 0 }
    }

    /// Add a notification with custom parameters
    pub fn add_notification(
        &mut self,
        mut notifications: Signal<Vec<Notification>>,
        message: String,
        level: NotificationLevel,
        duration: DurationMs,
    ) {
        let notification = Notification::new(self.next_id, message, level, duration);
        self.next_id += 1;
        notifications.push(notification);
    }

    /// Add a success notification with default duration
    pub fn add_success(&mut self, mut notifications: Signal<Vec<Notification>>, message: String) {
        let notification = Notification::success(self.next_id, message);
        self.next_id += 1;
        notifications.push(notification);
    }

    /// Add an error notification with default duration
    pub fn add_error(&mut self, mut notifications: Signal<Vec<Notification>>, message: String) {
        let notification = Notification::error(self.next_id, message);
        self.next_id += 1;
        notifications.push(notification);
    }

    /// Add an info notification with default duration
    pub fn add_info(&mut self, mut notifications: Signal<Vec<Notification>>, message: String) {
        let notification = Notification::info(self.next_id, message);
        self.next_id += 1;
        notifications.push(notification);
    }

    /// Add a warning notification with default duration
    pub fn add_warning(&mut self, mut notifications: Signal<Vec<Notification>>, message: String) {
        let notification = Notification::warning(self.next_id, message);
        self.next_id += 1;
        notifications.push(notification);
    }

    /// Remove a notification by ID
    pub fn remove_notification(
        &self,
        mut notifications: Signal<Vec<Notification>>,
        notification_id: u32,
    ) {
        notifications.retain(|n| n.id != notification_id);
    }

    /// Clear all notifications
    pub fn clear_all(&self, mut notifications: Signal<Vec<Notification>>) {
        notifications.clear();
    }

    /// Get the count of active notifications
    pub fn count(&self, notifications: Signal<Vec<Notification>>) -> Option<u32> {
        match u32::try_from(notifications().len()) {
            Ok(count) => Some(count),
            Err(_) => {
                tracing::error!("Notification count exceeded u32::MAX");
                None
            }
        }
    }
}

impl Default for NotificationService {
    fn default() -> Self {
        Self::new()
    }
}
