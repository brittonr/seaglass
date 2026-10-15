//! Panel content render adapter compatibility trait.
//!
//! Pure panel catalog facts live in [`super::panel_catalog`]. This module keeps
//! the Dioxus `Element` compatibility surface and adapts render requests through
//! the validated catalog before constructing panel content.

use dioxus::prelude::*;

/// Trait for panel content render factories.
///
/// Implementations provide transient Dioxus content for a known panel ID. Pure
/// availability and validation questions are routed through [`super::panel_catalog::PanelCatalog`]
/// via the default compatibility methods.
///
/// ## Usage
///
/// The layout system calls [`PanelContentFactory::render_panel_content`] when it
/// needs to render a panel. That adapter first validates catalog facts and then
/// calls [`PanelContentFactory::create_panel_content`] only for known panel IDs.
///
/// ## Example Implementation
///
/// ```ignore
/// #[derive(Clone)]
/// pub struct AppPanelFactory;
///
/// impl PanelContentFactory for AppPanelFactory {
///     fn create_panel_content(&self, panel_id: &str) -> Option<Element> {
///         match panel_id {
///             "nodes_panel" => Some(rsx! { NodeList {} }),
///             "main_content" => Some(rsx! { DataTable {} }),
///             "transformations" => Some(rsx! { TransformationList {} }),
///             _ => None,
///         }
///     }
///
///     fn get_available_panels(&self) -> Vec<super::panel_catalog::PanelInfo> {
///         vec![
///             super::panel_catalog::PanelInfo::new("nodes_panel", "Nodes")
///                 .with_description("Pipeline node browser"),
///             // ...
///         ]
///     }
/// }
/// ```
pub trait PanelContentFactory: Clone + 'static {
    /// Create panel content for the given panel ID.
    ///
    /// Returns `Some(Element)` if content can be rendered for the panel ID, or
    /// `None` if the renderer cannot create content. Use
    /// [`Self::render_panel_content`] when callers also need catalog validation.
    fn create_panel_content(&self, panel_id: &str) -> Option<Element>;

    /// Get information about all available panels.
    ///
    /// This is useful for UI that allows users to add new panels, showing them a
    /// list of available panel types.
    fn get_available_panels(&self) -> Vec<super::panel_catalog::PanelInfo>;

    /// Build the pure catalog request backing compatibility APIs.
    fn panel_catalog_request(&self) -> super::panel_catalog::PanelCatalogRequest {
        super::panel_catalog::PanelCatalogRequest::new(self.get_available_panels())
    }

    /// Build a validated pure panel catalog.
    fn panel_catalog(
        &self,
    ) -> super::panel_catalog::PanelCatalogResult<super::panel_catalog::PanelCatalog> {
        self.panel_catalog_request().into_catalog()
    }

    /// Look up a panel ID through the validated catalog.
    fn lookup_panel(
        &self,
        panel_id: &str,
    ) -> super::panel_catalog::PanelCatalogResult<super::panel_catalog::PanelLookup> {
        Ok(self.panel_catalog()?.lookup(panel_id))
    }

    /// Check if a panel ID is valid/known through the pure catalog.
    fn is_panel_valid(&self, panel_id: &str) -> bool {
        matches!(
            self.lookup_panel(panel_id),
            Ok(super::panel_catalog::PanelLookup::Found(_))
        )
    }

    /// Render panel content through the catalog-backed Dioxus adapter.
    fn render_panel_content(&self, panel_id: &str) -> PanelContentRenderOutcome {
        render_catalog_panel_content(self, panel_id)
    }
}

/// Result of catalog-backed Dioxus render adaptation.
pub enum PanelContentRenderOutcome {
    /// Catalog lookup succeeded and the renderer returned content.
    Rendered(Element),

    /// The panel ID was not present in the validated catalog.
    MissingPanel { panel_id: String },

    /// The catalog facts were invalid.
    InvalidCatalog(super::panel_catalog::PanelCatalogError),

    /// The panel ID was known, but the renderer returned no content.
    ContentUnavailable { panel_id: String },
}

impl PanelContentRenderOutcome {
    /// Whether this result contains rendered Dioxus content.
    #[must_use]
    pub const fn is_rendered(&self) -> bool {
        matches!(self, Self::Rendered(_))
    }
}

/// Render a panel through validated catalog facts and the compatibility factory.
pub fn render_catalog_panel_content<F>(
    panel_factory: &F,
    panel_id: &str,
) -> PanelContentRenderOutcome
where
    F: PanelContentFactory,
{
    match panel_factory.lookup_panel(panel_id) {
        Ok(super::panel_catalog::PanelLookup::Found(_panel)) => {
            match panel_factory.create_panel_content(panel_id) {
                Some(content) => PanelContentRenderOutcome::Rendered(content),
                None => PanelContentRenderOutcome::ContentUnavailable {
                    panel_id: panel_id.to_string(),
                },
            }
        }
        Ok(super::panel_catalog::PanelLookup::Missing { panel_id }) => {
            PanelContentRenderOutcome::MissingPanel { panel_id }
        }
        Err(error) => PanelContentRenderOutcome::InvalidCatalog(error),
    }
}

/// A simple panel content factory that uses a closure.
///
/// This is useful for quick prototyping or testing.
#[derive(Clone)]
pub struct ClosurePanelFactory<F>
where
    F: Fn(&str) -> Option<Element> + Clone + 'static,
{
    factory: F,
    panels: Vec<super::panel_catalog::PanelInfo>,
}

impl<F> ClosurePanelFactory<F>
where
    F: Fn(&str) -> Option<Element> + Clone + 'static,
{
    /// Create a new closure-based factory.
    ///
    /// This compatibility constructor is intentionally infallible. Use
    /// [`Self::try_new`] to reject invalid panel facts before storing them.
    #[must_use]
    pub fn new(factory: F, panels: Vec<super::panel_catalog::PanelInfo>) -> Self {
        Self { factory, panels }
    }

    /// Create a new closure-based factory with validated panel facts.
    pub fn try_new(
        factory: F,
        panels: Vec<super::panel_catalog::PanelInfo>,
    ) -> super::panel_catalog::PanelCatalogResult<Self> {
        super::panel_catalog::validate_panel_infos(&panels)?;
        Ok(Self { factory, panels })
    }
}

impl<F> PanelContentFactory for ClosurePanelFactory<F>
where
    F: Fn(&str) -> Option<Element> + Clone + 'static,
{
    fn create_panel_content(&self, panel_id: &str) -> Option<Element> {
        (self.factory)(panel_id)
    }

    fn get_available_panels(&self) -> Vec<super::panel_catalog::PanelInfo> {
        self.panels.clone()
    }
}

/// Empty panel factory that always returns no content.
///
/// Useful as a default when no factory is configured.
#[derive(Clone, Copy, Default)]
pub struct EmptyPanelFactory;

impl PanelContentFactory for EmptyPanelFactory {
    fn create_panel_content(&self, _panel_id: &str) -> Option<Element> {
        None
    }

    fn get_available_panels(&self) -> Vec<super::panel_catalog::PanelInfo> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN_PANEL_ID: &str = "known_panel";
    const MISSING_PANEL_ID: &str = "missing_panel";

    fn known_panel() -> crate::traits::panel_catalog::PanelInfo {
        crate::traits::panel_catalog::PanelInfo::new(KNOWN_PANEL_ID, "Known Panel")
    }

    fn render_known_panel(panel_id: &str) -> Option<Element> {
        if panel_id == KNOWN_PANEL_ID {
            Some(rsx! { div { "Known panel" } })
        } else {
            None
        }
    }

    fn render_no_panel(_panel_id: &str) -> Option<Element> {
        None
    }

    #[test]
    fn factory_validity_uses_pure_catalog_lookup() {
        let factory = ClosurePanelFactory::new(render_known_panel, vec![known_panel()]);

        assert!(factory.is_panel_valid(KNOWN_PANEL_ID));
        assert!(!factory.is_panel_valid(MISSING_PANEL_ID));
    }

    #[test]
    fn render_adapter_renders_known_panel() {
        let factory = ClosurePanelFactory::new(render_known_panel, vec![known_panel()]);

        assert!(factory.render_panel_content(KNOWN_PANEL_ID).is_rendered());
    }

    #[test]
    fn render_adapter_reports_unknown_panel_without_rendering() {
        let factory = ClosurePanelFactory::new(render_known_panel, vec![known_panel()]);

        assert!(matches!(
            factory.render_panel_content(MISSING_PANEL_ID),
            PanelContentRenderOutcome::MissingPanel { panel_id }
                if panel_id == MISSING_PANEL_ID
        ));
    }

    #[test]
    fn render_adapter_reports_known_panel_without_content() {
        let factory = ClosurePanelFactory::new(render_no_panel, vec![known_panel()]);

        assert!(matches!(
            factory.render_panel_content(KNOWN_PANEL_ID),
            PanelContentRenderOutcome::ContentUnavailable { panel_id }
                if panel_id == KNOWN_PANEL_ID
        ));
    }

    #[test]
    fn render_adapter_reports_invalid_catalog() {
        let factory = ClosurePanelFactory::new(
            render_known_panel,
            vec![
                known_panel(),
                crate::traits::panel_catalog::PanelInfo::new(KNOWN_PANEL_ID, "Duplicate Panel"),
            ],
        );

        assert!(!factory.is_panel_valid(KNOWN_PANEL_ID));
        assert!(matches!(
            factory.render_panel_content(KNOWN_PANEL_ID),
            PanelContentRenderOutcome::InvalidCatalog(
                crate::traits::panel_catalog::PanelCatalogError::DuplicatePanelId { panel_id }
            ) if panel_id == KNOWN_PANEL_ID
        ));
    }
}
