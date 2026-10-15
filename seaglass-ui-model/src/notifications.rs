//! Functional core: notification domain models
//!
//! This module contains the core notification types used throughout the application.
//! These models are UI-agnostic and represent the business domain of notifications.

/// Duration in milliseconds for WASM compatibility
pub type DurationMs = u64;

/// Types of notifications that can be displayed to users
#[derive(Clone, Debug, PartialEq)]
pub enum NotificationLevel {
    Success,
    Error,
    Info,
    Warning,
}

/// A notification message with metadata
#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    pub id: u32,
    pub message: String,
    pub level: NotificationLevel,
    pub duration: DurationMs,
}

impl Notification {
    /// Create a new notification
    pub fn new(id: u32, message: String, level: NotificationLevel, duration: DurationMs) -> Self {
        Self {
            id,
            message,
            level,
            duration,
        }
    }

    /// Create a success notification with default duration (3 seconds)
    pub fn success(id: u32, message: String) -> Self {
        Self::new(id, message, NotificationLevel::Success, 3000)
    }

    /// Create an error notification with default duration (5 seconds)
    pub fn error(id: u32, message: String) -> Self {
        Self::new(id, message, NotificationLevel::Error, 5000)
    }

    /// Create an info notification with default duration (3 seconds)
    pub fn info(id: u32, message: String) -> Self {
        Self::new(id, message, NotificationLevel::Info, 3000)
    }

    /// Create a warning notification with default duration (4 seconds)  
    pub fn warning(id: u32, message: String) -> Self {
        Self::new(id, message, NotificationLevel::Warning, 4000)
    }
}
