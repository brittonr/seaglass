//! Toast notification component for command feedback
//!
//! This module re-exports the toast components from seaglass-ui and provides
//! backward-compatible aliases.

// Re-export from seaglass-ui
#[allow(unused_imports)]
pub use seaglass_ui::components::toasts::{ToastContainer, ToastNotification};

/// Service for managing toast notifications (Legacy wrapper)
///
/// This is a legacy wrapper around NotificationService for backward compatibility.
/// New code should use NotificationService directly from the services layer.
pub struct ToastService {
    notification_service: crate::services::notification_service::NotificationService,
}

impl Default for ToastService {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastService {
    pub fn new() -> Self {
        Self {
            notification_service: crate::services::notification_service::NotificationService::new(),
        }
    }

    /// Access the underlying notification service for compatibility
    pub fn notification_service(
        &mut self,
    ) -> &mut crate::services::notification_service::NotificationService {
        &mut self.notification_service
    }
}
