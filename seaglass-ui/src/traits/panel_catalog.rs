//! Pure panel catalog facts and validation.
//!
//! This module is the functional core for panel metadata. It owns panel IDs,
//! titles, descriptions, icons, multiplicity policy, lookup, and validation.
//! It intentionally contains no Dioxus rendering types or shell APIs.

/// Result type for pure panel catalog operations.
pub type PanelCatalogResult<T> = Result<T, PanelCatalogError>;

/// Structured errors returned by panel catalog validation and requests.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PanelCatalogError {
    /// A panel ID was empty or only whitespace.
    #[error("panel id must not be empty")]
    EmptyPanelId,

    /// A panel title was empty or only whitespace.
    #[error("panel title must not be empty for panel `{panel_id}`")]
    EmptyPanelTitle { panel_id: String },

    /// A panel ID appeared more than once in the same catalog.
    #[error("panel id `{panel_id}` appears more than once")]
    DuplicatePanelId { panel_id: String },

    /// A lookup required a panel that is not present in the catalog.
    #[error("panel `{panel_id}` is not known in this catalog")]
    UnknownPanel { panel_id: String },

    /// A caller requested multiple instances for a single-instance panel.
    #[error("panel `{panel_id}` does not allow multiple instances")]
    MultipleInstancesDisallowed { panel_id: String },
}

/// Multiplicity policy for a panel type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelMultiplicity {
    /// At most one instance may be created.
    Single,

    /// Multiple instances may be created.
    Multiple,
}

impl PanelMultiplicity {
    /// Convert the compatibility boolean field into an explicit policy.
    #[must_use]
    pub const fn from_allow_multiple(allow_multiple: bool) -> Self {
        if allow_multiple {
            Self::Multiple
        } else {
            Self::Single
        }
    }

    /// Whether this policy permits more than one instance.
    #[must_use]
    pub const fn allows_multiple(self) -> bool {
        match self {
            Self::Single => false,
            Self::Multiple => true,
        }
    }
}

/// Information about an available panel type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelInfo {
    /// Unique identifier for the panel type.
    pub id: String,

    /// Human-readable title.
    pub title: String,

    /// Optional description of what the panel does.
    pub description: Option<String>,

    /// Optional icon identifier (application-specific).
    pub icon: Option<String>,

    /// Whether this panel can be instantiated multiple times.
    pub allow_multiple: bool,
}

impl PanelInfo {
    /// Create panel metadata with required fields.
    ///
    /// This compatibility constructor is intentionally infallible. Use
    /// [`Self::try_new`] or [`PanelCatalog::new`] when invalid data should fail
    /// before registration.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            icon: None,
            allow_multiple: false,
        }
    }

    /// Create validated panel metadata with required fields.
    pub fn try_new(id: impl Into<String>, title: impl Into<String>) -> PanelCatalogResult<Self> {
        let panel = Self::new(id, title);
        validate_panel_info(&panel)?;
        Ok(panel)
    }

    /// Set the description.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the icon.
    #[must_use]
    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Allow or disallow multiple instances.
    #[must_use]
    pub fn with_multiple(mut self, allow: bool) -> Self {
        self.allow_multiple = allow;
        self
    }

    /// Set multiplicity through the explicit policy type.
    #[must_use]
    pub fn with_multiplicity(mut self, multiplicity: PanelMultiplicity) -> Self {
        self.allow_multiple = multiplicity.allows_multiple();
        self
    }

    /// Return the explicit multiplicity policy for this panel.
    #[must_use]
    pub const fn multiplicity(&self) -> PanelMultiplicity {
        PanelMultiplicity::from_allow_multiple(self.allow_multiple)
    }
}

/// Request object for building a validated panel catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelCatalogRequest {
    panels: Vec<PanelInfo>,
}

impl PanelCatalogRequest {
    /// Create a catalog request from caller-provided panel facts.
    #[must_use]
    pub fn new(panels: Vec<PanelInfo>) -> Self {
        Self { panels }
    }

    /// Borrow the requested panel facts.
    #[must_use]
    pub fn panels(&self) -> &[PanelInfo] {
        &self.panels
    }

    /// Validate and store the requested panel facts in a catalog.
    pub fn into_catalog(self) -> PanelCatalogResult<PanelCatalog> {
        PanelCatalog::new(self.panels)
    }
}

/// Validated immutable panel catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelCatalog {
    panels: Vec<PanelInfo>,
}

impl PanelCatalog {
    /// Validate and store panel facts.
    pub fn new(panels: Vec<PanelInfo>) -> PanelCatalogResult<Self> {
        validate_panel_infos(&panels)?;
        Ok(Self { panels })
    }

    /// Borrow the validated panel list in caller-provided order.
    #[must_use]
    pub fn panels(&self) -> &[PanelInfo] {
        &self.panels
    }

    /// Return owned panel facts in caller-provided order.
    #[must_use]
    pub fn into_panels(self) -> Vec<PanelInfo> {
        self.panels
    }

    /// Look up a panel ID and return an explicit hit or miss.
    #[must_use]
    pub fn lookup(&self, panel_id: &str) -> PanelLookup {
        self.panels
            .iter()
            .find(|panel| panel.id == panel_id)
            .cloned()
            .map(PanelLookup::Found)
            .unwrap_or_else(|| PanelLookup::Missing {
                panel_id: panel_id.to_string(),
            })
    }

    /// Whether a panel ID is present in this catalog.
    #[must_use]
    pub fn contains(&self, panel_id: &str) -> bool {
        matches!(self.lookup(panel_id), PanelLookup::Found(_))
    }

    /// Return a panel only when it allows multiple instances.
    pub fn require_multiple(&self, panel_id: &str) -> PanelCatalogResult<PanelInfo> {
        match self.lookup(panel_id) {
            PanelLookup::Found(panel) if panel.allow_multiple => Ok(panel),
            PanelLookup::Found(panel) => {
                Err(PanelCatalogError::MultipleInstancesDisallowed { panel_id: panel.id })
            }
            PanelLookup::Missing { panel_id } => Err(PanelCatalogError::UnknownPanel { panel_id }),
        }
    }
}

/// Explicit result of looking up a panel ID in a validated catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelLookup {
    /// The panel ID is known.
    Found(PanelInfo),

    /// The panel ID is not registered in the catalog.
    Missing { panel_id: String },
}

impl PanelLookup {
    /// Whether this lookup found a known panel.
    #[must_use]
    pub const fn is_found(&self) -> bool {
        matches!(self, Self::Found(_))
    }

    /// Return the panel facts when the lookup found a known panel.
    #[must_use]
    pub fn panel(&self) -> Option<&PanelInfo> {
        match self {
            Self::Found(panel) => Some(panel),
            Self::Missing { .. } => None,
        }
    }
}

/// Validate a panel slice without storing it.
pub fn validate_panel_infos(panels: &[PanelInfo]) -> PanelCatalogResult<()> {
    let mut seen_ids = std::collections::BTreeSet::new();

    for panel in panels {
        validate_panel_info(panel)?;
        if !seen_ids.insert(panel.id.clone()) {
            return Err(PanelCatalogError::DuplicatePanelId {
                panel_id: panel.id.clone(),
            });
        }
    }

    Ok(())
}

fn validate_panel_info(panel: &PanelInfo) -> PanelCatalogResult<()> {
    if panel.id.trim().is_empty() {
        return Err(PanelCatalogError::EmptyPanelId);
    }

    if panel.title.trim().is_empty() {
        return Err(PanelCatalogError::EmptyPanelTitle {
            panel_id: panel.id.clone(),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SINGLE_PANEL_ID: &str = "single_panel";
    const MULTI_PANEL_ID: &str = "multi_panel";
    const MISSING_PANEL_ID: &str = "missing_panel";

    fn single_panel() -> PanelInfo {
        PanelInfo::new(SINGLE_PANEL_ID, "Single Panel")
    }

    fn multi_panel() -> PanelInfo {
        PanelInfo::new(MULTI_PANEL_ID, "Multi Panel").with_multiplicity(PanelMultiplicity::Multiple)
    }

    #[test]
    fn valid_single_panel_catalog_lists_and_looks_up_panel() {
        let catalog = PanelCatalogRequest::new(vec![single_panel()])
            .into_catalog()
            .expect("valid single panel catalog");

        assert_eq!(catalog.panels(), &[single_panel()]);
        assert!(matches!(
            catalog.lookup(SINGLE_PANEL_ID),
            PanelLookup::Found(panel) if panel.id == SINGLE_PANEL_ID
        ));
    }

    #[test]
    fn valid_multi_panel_catalog_preserves_multiplicity_policy() {
        let catalog = PanelCatalog::new(vec![single_panel(), multi_panel()])
            .expect("valid multi panel catalog");

        assert_eq!(
            catalog
                .require_multiple(MULTI_PANEL_ID)
                .expect("multi panel allows multiple instances")
                .multiplicity(),
            PanelMultiplicity::Multiple
        );
        assert_eq!(single_panel().multiplicity(), PanelMultiplicity::Single);
    }

    #[test]
    fn unknown_panel_lookup_returns_explicit_miss() {
        let catalog = PanelCatalog::new(vec![single_panel()]).expect("valid panel catalog");

        assert_eq!(
            catalog.lookup(MISSING_PANEL_ID),
            PanelLookup::Missing {
                panel_id: MISSING_PANEL_ID.to_string(),
            }
        );
    }

    #[test]
    fn empty_panel_id_is_rejected() {
        let err = PanelInfo::try_new("", "Missing ID").expect_err("empty id must fail");

        assert_eq!(err, PanelCatalogError::EmptyPanelId);
    }

    #[test]
    fn empty_panel_title_is_rejected() {
        let err = PanelCatalog::new(vec![PanelInfo::new(SINGLE_PANEL_ID, "")])
            .expect_err("empty title must fail");

        assert_eq!(
            err,
            PanelCatalogError::EmptyPanelTitle {
                panel_id: SINGLE_PANEL_ID.to_string(),
            }
        );
    }

    #[test]
    fn duplicate_panel_ids_are_rejected() {
        let duplicate = PanelInfo::new(SINGLE_PANEL_ID, "Duplicate Panel");
        let err = PanelCatalog::new(vec![single_panel(), duplicate])
            .expect_err("duplicate panel ids must fail");

        assert_eq!(
            err,
            PanelCatalogError::DuplicatePanelId {
                panel_id: SINGLE_PANEL_ID.to_string(),
            }
        );
    }

    #[test]
    fn multiple_request_for_single_panel_is_rejected() {
        let catalog = PanelCatalog::new(vec![single_panel()]).expect("valid panel catalog");
        let err = catalog
            .require_multiple(SINGLE_PANEL_ID)
            .expect_err("single panel must reject multiple-instance request");

        assert_eq!(
            err,
            PanelCatalogError::MultipleInstancesDisallowed {
                panel_id: SINGLE_PANEL_ID.to_string(),
            }
        );
    }
}
