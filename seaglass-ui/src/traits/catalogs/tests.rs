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
