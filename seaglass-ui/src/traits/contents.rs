//! Panel content render adapter compatibility trait.
//!
//! Pure panel catalog facts live in [`super::catalogs`]. This module keeps
//! the Dioxus `Element` compatibility surface and adapts render requests through
//! the validated catalog before constructing panel content.

use dioxus::prelude::*;

/// Trait for panel content render factories.
///
/// Implementations provide transient Dioxus content and their available panel
/// metadata. [`PanelContentFactoryExt`] supplies catalog validation and render
/// adaptation without allowing providers to override those shared decisions.
pub trait PanelContentFactory: Clone + 'static {
    /// Create panel content for a known panel ID.
    ///
    /// Returns `None` when the renderer cannot create the requested content.
    fn create_panel_content(&self, panel_id: &str) -> Option<Element>;

    /// Get information about all available panels.
    fn get_available_panels(&self) -> Vec<super::catalogs::PanelInfo>;
}

/// Derived catalog and rendering operations shared by all panel factories.
pub trait PanelContentFactoryExt: PanelContentFactory {
    /// Build the pure catalog request backing the renderer.
    fn panel_catalog_request(&self) -> super::catalogs::PanelCatalogRequest;

    /// Build a validated pure panel catalog.
    fn panel_catalog(
        &self,
    ) -> super::catalogs::PanelCatalogResult<super::catalogs::PanelCatalog>;

    /// Look up a panel ID through the validated catalog.
    fn lookup_panel(
        &self,
        panel_id: &str,
    ) -> super::catalogs::PanelCatalogResult<super::catalogs::PanelLookup>;

    /// Check if a panel ID is valid/known through the pure catalog.
    fn is_panel_valid(&self, panel_id: &str) -> bool;

    /// Render panel content through the catalog-backed Dioxus adapter.
    fn render_panel_content(&self, panel_id: &str) -> PanelContentRenderOutcome;
}

impl<T: PanelContentFactory> PanelContentFactoryExt for T {
    fn panel_catalog_request(&self) -> super::catalogs::PanelCatalogRequest {
        super::catalogs::PanelCatalogRequest::new(self.get_available_panels())
    }

    fn panel_catalog(
        &self,
    ) -> super::catalogs::PanelCatalogResult<super::catalogs::PanelCatalog> {
        self.panel_catalog_request().into_catalog()
    }

    fn lookup_panel(
        &self,
        panel_id: &str,
    ) -> super::catalogs::PanelCatalogResult<super::catalogs::PanelLookup> {
        Ok(self.panel_catalog()?.lookup(panel_id))
    }

    fn is_panel_valid(&self, panel_id: &str) -> bool {
        matches!(
            self.lookup_panel(panel_id),
            Ok(super::catalogs::PanelLookup::Found(_))
        )
    }

    fn render_panel_content(&self, panel_id: &str) -> PanelContentRenderOutcome {
        render_catalog_panel_content(self, panel_id)
    }
}

/// Result of catalog-backed Dioxus render adaptation.
/// Closed render outcomes; adding one requires updating zone fallback behavior.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
pub enum PanelContentRenderOutcome {
    /// Catalog lookup succeeded and the renderer returned content.
    Rendered(Element),

    /// The panel ID was not present in the validated catalog.
    MissingPanel { panel_id: String },

    /// The catalog facts were invalid.
    InvalidCatalog(super::catalogs::PanelCatalogError),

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
        Ok(super::catalogs::PanelLookup::Found(_panel)) => {
            match panel_factory.create_panel_content(panel_id) {
                Some(content) => PanelContentRenderOutcome::Rendered(content),
                None => PanelContentRenderOutcome::ContentUnavailable {
                    panel_id: panel_id.to_string(),
                },
            }
        }
        Ok(super::catalogs::PanelLookup::Missing { panel_id }) => {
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
    panels: Vec<super::catalogs::PanelInfo>,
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
    pub fn new(factory: F, panels: Vec<super::catalogs::PanelInfo>) -> Self {
        Self { factory, panels }
    }

    /// Create a new closure-based factory with validated panel facts.
    pub fn try_new(
        factory: F,
        panels: Vec<super::catalogs::PanelInfo>,
    ) -> super::catalogs::PanelCatalogResult<Self> {
        super::catalogs::validate_panel_infos(&panels)?;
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

    fn get_available_panels(&self) -> Vec<super::catalogs::PanelInfo> {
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

    fn get_available_panels(&self) -> Vec<super::catalogs::PanelInfo> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN_PANEL_ID: &str = "known_panel";
    const MISSING_PANEL_ID: &str = "missing_panel";

    fn known_panel() -> crate::traits::PanelInfo {
        crate::traits::PanelInfo::new(KNOWN_PANEL_ID, "Known Panel")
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
                crate::traits::PanelInfo::new(KNOWN_PANEL_ID, "Duplicate Panel"),
            ],
        );

        assert!(!factory.is_panel_valid(KNOWN_PANEL_ID));
        assert!(matches!(
            factory.render_panel_content(KNOWN_PANEL_ID),
            PanelContentRenderOutcome::InvalidCatalog(
                crate::traits::PanelCatalogError::DuplicatePanelId { panel_id }
            ) if panel_id == KNOWN_PANEL_ID
        ));
    }
}
