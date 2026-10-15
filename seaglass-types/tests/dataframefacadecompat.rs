#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#[path = "dataframefacadecompat/support.rs"]
mod support;

const LEGACY_DATAFRAME_CONVERSIONS: &str = include_str!("../src/dataframe/conversions.rs");
static OWNER_DATAFRAME_CONVERSIONS: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    support::workspace_source("seaglass-dataframe-model/src/dataframe/conversions.rs")
});
static VIEWMODEL_AGENT_HOST: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| support::workspace_source("seaglass-viewmodel/src/agent_host.rs"));
static VIEWMODEL_AGENT_ARTIFACT_ADAPTER: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| {
        support::workspace_source("seaglass-viewmodel/src/adapters/agent_artifacts.rs")
    });
const DATAFRAME_CONVERSIONS_TRAIT: &str = "DataFrameConversions";
const LEGACY_DATAFRAME_FACADE_PATH: &str = "dataframe/conversions.rs";
const FIRST_ROW_INDEX: usize = 0;
const OUT_OF_RANGE_PAGE: usize = 99;
const PAGE_SIZE_ROWS: usize = 1;
const SAMPLE_COLUMN_NAME: &str = "name";
const SAMPLE_VALUE: &str = "alpha";
const FACADE_RETIREMENT_STATUS: &str = "Retirement status";
const FACADE_OWNER_IMPORT: &str = "seaglass_dataframe_model::dataframe_conversions";
const FACADE_REMOVAL_GATE: &str = "Removal gate";
const OWNER_DATAFRAME_CONVERSION_IMPORT: &str = "seaglass_dataframe_model::dataframe_conversions";
const LEGACY_IMPORT_FIXTURE_PATH: &str = "fixture/legacy_dataframe_import.rs";

#[test]
fn owner_dataframe_conversion_trait_import_compiles() {
    support::assert_owner_dataframe_conversions::<polars::prelude::DataFrame>();
}

#[test]
fn legacy_dataframe_facade_preserves_success_mapping() {
    let frame = support::sample_frame();

    let Ok(rows) = seaglass_types::dataframe_conversions::DataFrameConversions::to_row_maps(&frame)
    else {
        assert!(false, "legacy facade should convert valid row maps");
        return;
    };
    let Some(value) = rows[FIRST_ROW_INDEX].get(SAMPLE_COLUMN_NAME) else {
        assert!(false, "sample column should exist");
        return;
    };

    assert_eq!(value, &serde_json::Value::String(SAMPLE_VALUE.to_string()));
}

#[test]
fn legacy_dataframe_facade_maps_page_errors_to_legacy_error_surface() {
    let frame = support::sample_frame();

    let error = seaglass_types::dataframe_conversions::DataFrameConversions::get_page(
        &frame,
        OUT_OF_RANGE_PAGE,
        PAGE_SIZE_ROWS,
    )
    .expect_err("out-of-range page should fail through legacy facade");

    assert!(
        error.to_string().contains("out of range"),
        "legacy error should preserve out-of-range context: {error}"
    );
}

#[test]
fn dataframe_facade_documents_owner_and_removal_gate() {
    assert!(
        LEGACY_DATAFRAME_CONVERSIONS.contains(FACADE_RETIREMENT_STATUS),
        "facade docs should name staged retirement status"
    );
    assert!(
        LEGACY_DATAFRAME_CONVERSIONS.contains(FACADE_OWNER_IMPORT),
        "facade docs should point new callers at the owner crate"
    );
    assert!(
        LEGACY_DATAFRAME_CONVERSIONS.contains(FACADE_REMOVAL_GATE),
        "facade docs should describe the removal gate"
    );
}

#[test]
fn production_callers_use_dataframe_owner_imports() {
    let audit = support::assert_no_legacy_dataframe_conversion_import(&[
        support::SourceFile {
            path: "seaglass-viewmodel/src/agent_host.rs",
            source: VIEWMODEL_AGENT_HOST.as_str(),
        },
        support::SourceFile {
            path: "seaglass-viewmodel/src/adapters/agent_artifacts.rs",
            source: VIEWMODEL_AGENT_ARTIFACT_ADAPTER.as_str(),
        },
    ]);
    assert!(
        audit.is_ok(),
        "production viewmodel callers should avoid legacy dataframe facade imports: {audit:?}"
    );
    assert!(
        !VIEWMODEL_AGENT_HOST.contains(OWNER_DATAFRAME_CONVERSION_IMPORT),
        "agent host should delegate dataframe conversions to the artifact adapter"
    );
    assert!(
        VIEWMODEL_AGENT_ARTIFACT_ADAPTER.contains(OWNER_DATAFRAME_CONVERSION_IMPORT),
        "agent artifact adapter should import dataframe conversions from the owner crate"
    );
}

#[test]
fn legacy_dataframe_conversion_import_fails_audit() {
    let sources = [support::SourceFile {
        path: LEGACY_IMPORT_FIXTURE_PATH,
        source: "use seaglass_types::dataframe_conversions::DataFrameConversions;",
    }];

    let error = support::assert_no_legacy_dataframe_conversion_import(&sources)
        .expect_err("legacy dataframe facade import should fail production audit");

    assert!(
        error.contains(LEGACY_IMPORT_FIXTURE_PATH),
        "audit error should name legacy import file: {error}"
    );
}

#[test]
fn dataframe_facade_duplicate_trait_is_allowlisted() {
    let allowlist = [support::TraitAllowlistEntry {
        path: LEGACY_DATAFRAME_FACADE_PATH,
        trait_name: DATAFRAME_CONVERSIONS_TRAIT,
        owner_source: OWNER_DATAFRAME_CONVERSIONS.as_str(),
        reason: "legacy facade maps dataframe-model conversion errors to CommonError",
    }];
    let sources = [support::SourceFile {
        path: LEGACY_DATAFRAME_FACADE_PATH,
        source: LEGACY_DATAFRAME_CONVERSIONS,
    }];

    let audit = support::assert_facade_trait_audit(&sources, &allowlist);
    assert!(
        audit.is_ok(),
        "dataframe facade duplicate trait audit should pass: {audit:?}"
    );
}

#[test]
fn unallowlisted_dataframe_facade_trait_fails_audit() {
    let sources = [support::SourceFile {
        path: LEGACY_DATAFRAME_FACADE_PATH,
        source: "pub trait UnexpectedDataFrameFacade {}",
    }];
    let allowlist = [];

    let error = support::assert_facade_trait_audit(&sources, &allowlist)
        .expect_err("unallowlisted dataframe facade trait should fail audit");

    assert!(
        error.contains("UnexpectedDataFrameFacade"),
        "audit error should name unallowlisted trait: {error}"
    );
}
