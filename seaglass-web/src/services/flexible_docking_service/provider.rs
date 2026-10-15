//! FlexibleDockingProvider Dioxus component.

use dioxus::prelude::*;

fn recover_or_fallback<T, E, F>(result: Result<T, E>, fallback: F) -> T
where
    E: std::fmt::Display,
    F: FnOnce() -> T,
{
    match result {
        Ok(value) => value,
        Err(error) => {
            tracing::warn!(
                error = %error,
                "Flexible docking service initialization failed; falling back to empty layout"
            );
            fallback()
        }
    }
}

fn build_with<F>(factory: F) -> super::FlexibleDockingService
where
    F: FnOnce() -> Result<super::FlexibleDockingService, super::FlexibleDockingError>,
{
    recover_or_fallback(factory(), super::FlexibleDockingService::fallback)
}

fn build_default() -> super::FlexibleDockingService {
    build_with(super::FlexibleDockingService::new)
}

/// Provider component for flexible docking
#[component]
pub fn FlexibleDockingProvider(children: Element) -> Element {
    use_context_provider(|| {
        tracing::debug!("Creating FlexibleDockingService");

        let service = build_default();

        #[cfg(target_arch = "wasm32")]
        {
            let adapter = service.adapter.read();
            let zones = adapter.get_legacy_zones();
            tracing::debug!(
                "FlexibleDockingService created with {} zones: {:?}",
                zones.len(),
                zones
            );

            let tree = &adapter.tree;
            let all_zones = tree.get_all_zone_ids();
            tracing::debug!("Layout tree has {} total zones", all_zones.len());

            for zone_id in &all_zones {
                if let Some(zone) = tree.find_zone(zone_id) {
                    if let Some(content) = zone.zone_content() {
                        tracing::debug!(
                            "  Zone {}: {} panels, metadata: {:?}",
                            zone_id.0,
                            content.panels.len(),
                            content.metadata
                        );
                    }
                }
            }
        }

        service
    });

    rsx! {
        {children}
    }
}

#[cfg(test)]
mod tests {
    const SUCCESS_VALUE: u32 = 7;
    const FALLBACK_VALUE: u32 = 99;

    #[test]
    fn recover_or_fallback_returns_success_value() {
        let value = super::recover_or_fallback::<_, super::super::FlexibleDockingError, _>(
            Ok(SUCCESS_VALUE),
            || FALLBACK_VALUE,
        );
        assert_eq!(value, SUCCESS_VALUE);
    }

    #[test]
    fn recover_or_fallback_uses_fallback_on_error() {
        let value = super::recover_or_fallback::<_, super::super::FlexibleDockingError, _>(
            Err(super::super::FlexibleDockingError::IntegrationError(
                "corrupt persisted layout".to_string(),
            )),
            || FALLBACK_VALUE,
        );
        assert_eq!(value, FALLBACK_VALUE);
    }
}
