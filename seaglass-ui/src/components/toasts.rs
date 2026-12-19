//! Toast notification components backed by Meteorite overlays.
//!
//! Provides UI components for displaying Seaglass notifications while keeping
//! notification state in the Seaglass shell.

use dioxus::prelude::*;

// Seaglass does not use Meteorite's expiry projection. Keep this adapter deterministic
// until the notification model receives a caller-owned monotonic observation.
const LEGACY_NOTIFICATION_CREATED_AT_MS: u64 = 0;

/// Toast notification container
#[component]
pub fn ToastContainer(
    toasts: Signal<Vec<seaglass_ui_model::notifications::Notification>>,
) -> Element {
    let toast_data = toasts()
        .iter()
        .cloned()
        .map(notification_to_meteorite)
        .collect();

    rsx! {
        met_overlay::toast::ToastContainer {
            toasts: toast_data,
            testid: Some("toast-container"),
            classes: toast_legacy_classes(),
            on_dismiss: move |id| {
                toasts.retain(|toast| toast.id != id);
            }
        }
    }
}

/// Individual toast notification
#[component]
pub fn ToastNotification(
    toast: seaglass_ui_model::notifications::Notification,
    on_dismiss: EventHandler<u32>,
) -> Element {
    rsx! {
        met_overlay::toast::ToastNotification {
            toast: notification_to_meteorite(toast),
            on_dismiss,
            classes: toast_legacy_classes(),
        }
    }
}

fn notification_to_meteorite(
    notification: seaglass_ui_model::notifications::Notification,
) -> met_overlay::toast::ToastData {
    met_overlay::toast::ToastData {
        id: notification.id,
        message: notification.message,
        level: notification_level_to_meteorite(notification.level),
        created_at_ms: LEGACY_NOTIFICATION_CREATED_AT_MS,
        duration_ms: notification.duration,
    }
}

const fn notification_level_to_meteorite(
    level: seaglass_ui_model::notifications::NotificationLevel,
) -> met_overlay::toast::ToastLevel {
    match level {
        seaglass_ui_model::notifications::NotificationLevel::Success => {
            met_overlay::toast::ToastLevel::Success
        }
        seaglass_ui_model::notifications::NotificationLevel::Error => {
            met_overlay::toast::ToastLevel::Error
        }
        seaglass_ui_model::notifications::NotificationLevel::Info => {
            met_overlay::toast::ToastLevel::Info
        }
        seaglass_ui_model::notifications::NotificationLevel::Warning => {
            met_overlay::toast::ToastLevel::Warning
        }
    }
}

fn toast_legacy_classes() -> met_overlay::toast::ToastClasses {
    met_overlay::toast::ToastClasses {
        container: "toast-container".to_string(),
        toast: "alert toast".to_string(),
        icon: "toast-icon".to_string(),
        message: "toast-message flex-1".to_string(),
        content: "flex items-center gap-2".to_string(),
        success: "alert-success".to_string(),
        error: "alert-error".to_string(),
        info: "alert-info".to_string(),
        warning: "alert-warning".to_string(),
        alert_icon: "alert-icon".to_string(),
        alert_content: "alert-content".to_string(),
        alert_title: "alert-title".to_string(),
        alert_body: "alert-description".to_string(),
        alert_dismiss: "alert-dismiss".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTIFICATION_ID: u32 = 7;
    const NOTIFICATION_DURATION_MS: u64 = 2_500;
    const NOTIFICATION_MESSAGE: &str = "Saved";

    #[test]
    fn notification_level_mapping_preserves_warning() {
        assert_eq!(
            notification_level_to_meteorite(
                seaglass_ui_model::notifications::NotificationLevel::Warning
            ),
            met_overlay::toast::ToastLevel::Warning
        );
    }

    #[test]
    fn notification_mapping_preserves_fields() {
        let notification = seaglass_ui_model::notifications::Notification {
            id: NOTIFICATION_ID,
            message: NOTIFICATION_MESSAGE.to_string(),
            level: seaglass_ui_model::notifications::NotificationLevel::Success,
            duration: NOTIFICATION_DURATION_MS,
        };
        let mapped = notification_to_meteorite(notification);

        assert_eq!(mapped.id, NOTIFICATION_ID);
        assert_eq!(mapped.message, NOTIFICATION_MESSAGE);
        assert_eq!(mapped.level, met_overlay::toast::ToastLevel::Success);
        assert_eq!(mapped.created_at_ms, LEGACY_NOTIFICATION_CREATED_AT_MS);
        assert_eq!(mapped.duration_ms, NOTIFICATION_DURATION_MS);
    }

    #[test]
    fn toast_legacy_classes_preserve_css_hooks() {
        let classes = toast_legacy_classes();

        assert_eq!(classes.container, "toast-container");
        assert_eq!(classes.toast, "alert toast");
        assert_eq!(classes.success, "alert-success");
        assert_eq!(classes.error, "alert-error");
        assert_eq!(classes.info, "alert-info");
        assert_eq!(classes.warning, "alert-warning");
        assert_eq!(classes.icon, "toast-icon");
        assert_eq!(classes.message, "toast-message flex-1");
    }
}
