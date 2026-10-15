const TRAIT_DECLARATION_PREFIX: &str = "pub trait ";
const LEGACY_DATAFRAME_CONVERSION_IMPORT: &str = "seaglass_types::dataframe_conversions";
const SAMPLE_VALUE: &str = "alpha";

#[derive(Clone, Copy)]
pub(super) struct SourceFile {
    pub(super) path: &'static str,
    pub(super) source: &'static str,
}

#[derive(Clone, Copy)]
pub(super) struct TraitAllowlistEntry {
    pub(super) path: &'static str,
    pub(super) trait_name: &'static str,
    pub(super) owner_source: &'static str,
    pub(super) reason: &'static str,
}

struct TraitDeclarationQuery<'a> {
    source: &'a str,
    trait_name: &'a str,
}

struct AllowlistQuery<'a> {
    path: &'a str,
    trait_name: &'a str,
    allowlist: &'a [TraitAllowlistEntry],
}

pub(super) fn assert_owner_dataframe_conversions<
    T: seaglass_dataframe_model::dataframe_conversions::DataFrameConversions,
>() {
}

pub(super) fn assert_no_legacy_dataframe_conversion_import(
    sources: &[SourceFile],
) -> Result<(), String> {
    let mut errors = Vec::with_capacity(sources.len());
    for source in sources {
        if source.source.contains(LEGACY_DATAFRAME_CONVERSION_IMPORT) {
            errors.push(source.path.to_string());
        }
    }

    if errors.is_empty() {
        return Ok(());
    }

    Err(format!(
        "legacy dataframe conversion imports found: {}",
        errors.join(", ")
    ))
}

pub(super) fn workspace_source(relative_path: &str) -> String {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(workspace_root) = manifest_dir.parent() else {
        assert!(
            false,
            "seaglass-types manifest must have a workspace parent"
        );
        return String::new();
    };
    match std::fs::read_to_string(workspace_root.join(relative_path)) {
        Ok(source) => source,
        Err(error) => {
            assert!(false, "workspace audit source must be readable: {error}");
            String::new()
        }
    }
}

pub(super) fn sample_frame() -> polars::prelude::DataFrame {
    match polars::df!("name" => &[SAMPLE_VALUE]) {
        Ok(frame) => frame,
        Err(error) => {
            assert!(false, "sample dataframe should build: {error}");
            polars::prelude::DataFrame::empty()
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional audit core returns structured errors while test-shell callers own assertions"
    )
)]
pub(super) fn assert_facade_trait_audit(
    sources: &[SourceFile],
    allowlist: &[TraitAllowlistEntry],
) -> Result<(), String> {
    assert_allowlist_has_owner_traits(allowlist)?;

    let mut errors = Vec::with_capacity(sources.len());
    for source in sources {
        for trait_name in declared_traits(source.source) {
            if !is_allowlisted(AllowlistQuery {
                path: source.path,
                trait_name: trait_name.as_str(),
                allowlist,
            }) {
                errors.push(format!("{}::{trait_name}", source.path));
            }
        }
    }

    if errors.is_empty() {
        return Ok(());
    }

    Err(format!(
        "unallowlisted facade trait declarations: {}",
        errors.join(", ")
    ))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional allowlist validator returns structured errors while test-shell callers own assertions"
    )
)]
fn assert_allowlist_has_owner_traits(allowlist: &[TraitAllowlistEntry]) -> Result<(), String> {
    for entry in allowlist {
        if entry.reason.trim().is_empty() {
            return Err(format!(
                "allowlist entry {} has no reason",
                entry.trait_name
            ));
        }
        if !source_declares_trait(TraitDeclarationQuery {
            source: entry.owner_source,
            trait_name: entry.trait_name,
        }) {
            return Err(format!(
                "allowlist entry {} is missing owner trait declaration",
                entry.trait_name
            ));
        }
    }
    Ok(())
}

fn declared_traits(source: &str) -> Vec<String> {
    source.lines().filter_map(declared_trait_name).collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "source-line iteration and owned trait-name collection are not const-compatible"
    )
)]
fn source_declares_trait(query: TraitDeclarationQuery<'_>) -> bool {
    declared_traits(query.source)
        .into_iter()
        .any(|declared| declared == query.trait_name)
}

fn declared_trait_name(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix(TRAIT_DECLARATION_PREFIX)?;
    let name = rest
        .split(|character: char| {
            character == '<' || character == ':' || character == '{' || character.is_whitespace()
        })
        .next()?;
    Some(name.to_string())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "slice iteration and stable string equality are not const-compatible"
    )
)]
fn is_allowlisted(query: AllowlistQuery<'_>) -> bool {
    query
        .allowlist
        .iter()
        .any(|entry| entry.path == query.path && entry.trait_name == query.trait_name)
}
