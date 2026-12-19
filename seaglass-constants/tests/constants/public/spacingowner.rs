const GENERATED_SPACING_ARTIFACT: &str = include_str!("../../../src/generated/spacing.rs");
const SPACING_NICKEL_SOURCE: &str =
    include_str!("../../../../seaglass-config-nickel/src/configs/spacing.ncl");
const GENERATED_SPACING_MARKER: &str = "@generated";
const GENERATED_SPACING_SOURCE_PATH: &str = "configs/spacing.ncl";
const GENERATED_SPACING_MD_DECL: &str = "pub const MD: &str = \"8px\";";
const SOURCE_SPACING_MD_FACT: &str = "md = 8";
const EXPECTED_SPACING_MD_CSS_DECL: &str = "--spacing-md: 8px;";
const DRIFTED_SPACING_SOURCE_PATH: &str = "configs/layout-spacing.ncl";
const DRIFTED_SPACING_MD_DECL: &str = "pub const MD: &str = \"9px\";";
const DRIFTED_SOURCE_SPACING_MD_FACT: &str = "md = 9";
const DRIFTED_SPACING_MD_CSS_DECL: &str = "--spacing-md: 9px;";

#[derive(Debug, PartialEq, Eq)]
enum SpacingOwnerContractError {
    MissingGeneratedMarker,
    MissingGeneratedSourcePath,
    MissingGeneratedSpacingValue,
    MissingSourceSpacingValue,
    MissingCssSpacingValue,
}

struct SpacingOwnerSources<'a> {
    generated_artifact: &'a str,
    nickel_source: &'a str,
    css_variables: &'a str,
}

struct SpacingFactRequest<'a> {
    source: &'a str,
    expected: &'a str,
    missing: SpacingOwnerContractError,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable substring search is not const-compatible on the pinned compiler"
    )
)]
fn require_spacing_fact(request: SpacingFactRequest<'_>) -> Result<(), SpacingOwnerContractError> {
    if request.source.contains(request.expected) {
        Ok(())
    } else {
        Err(request.missing)
    }
}

fn validate_generated_spacing_contract(
    generated_artifact: &str,
) -> Result<(), SpacingOwnerContractError> {
    require_spacing_fact(SpacingFactRequest {
        source: generated_artifact,
        expected: GENERATED_SPACING_MARKER,
        missing: SpacingOwnerContractError::MissingGeneratedMarker,
    })?;
    require_spacing_fact(SpacingFactRequest {
        source: generated_artifact,
        expected: GENERATED_SPACING_SOURCE_PATH,
        missing: SpacingOwnerContractError::MissingGeneratedSourcePath,
    })?;
    require_spacing_fact(SpacingFactRequest {
        source: generated_artifact,
        expected: GENERATED_SPACING_MD_DECL,
        missing: SpacingOwnerContractError::MissingGeneratedSpacingValue,
    })
}

fn validate_spacing_owner_contract(
    sources: SpacingOwnerSources<'_>,
) -> Result<(), SpacingOwnerContractError> {
    validate_generated_spacing_contract(sources.generated_artifact)?;
    require_spacing_fact(SpacingFactRequest {
        source: sources.nickel_source,
        expected: SOURCE_SPACING_MD_FACT,
        missing: SpacingOwnerContractError::MissingSourceSpacingValue,
    })?;
    require_spacing_fact(SpacingFactRequest {
        source: sources.css_variables,
        expected: EXPECTED_SPACING_MD_CSS_DECL,
        missing: SpacingOwnerContractError::MissingCssSpacingValue,
    })
}
