#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
// r[verify type-relocation.trait-seams.owner-traits]
// r[verify type-relocation.trait-seams.owner-traits.owner-imports]
// r[verify type-relocation.trait-seams.owner-traits.no-duplicate-facade]
// r[verify type-relocation.trait-seams.owner-traits.compatibility]
const VALIDATION_FORMAT_CONVERTERS: &str =
    include_str!("../src/rule_export/format_converters/mod.rs");
const VALIDATION_CONVERTERS: &str = include_str!("../src/validation/converters.rs");
const VALIDATION_IO_FORMAT_CONVERTERS: &str =
    include_str!("../../seaglass-validation-io/src/rule_export/format_converters/mod.rs");
const VALIDATION_CORE_CONVERTERS: &str =
    include_str!("../../seaglass-validation-core/src/validation/converters/mod.rs");
const TRAIT_DECLARATION_PREFIX: &str = "pub trait ";
const JSON_EXTENSION: &str = "json";
const UNKNOWN_EXTENSION: &str = "unsupported";

#[test]
fn owner_validation_traits_import_compile() {
    assert_format_converter::<seaglass_validation_io::rule_export::format_converters::JsonConverter>(
    );
    assert_format_converter::<
        seaglass_validation::io_owner::rule_export::format_converters::JsonConverter,
    >();
    assert_to_advanced_rule::<
        seaglass_validation_core::validation::column_validation::ValidationIssue,
    >();
    assert_to_advanced_rules::<
        seaglass_validation_core::validation::column_validation::ValidationResult,
    >();
    assert_to_advanced_rule::<
        seaglass_validation::core_owner::validation::column_validation::ValidationIssue,
    >();
}

#[test]
fn validation_io_owner_accepts_supported_report_extension() {
    let format = seaglass_validation::io_owner::validation_export::ExportFormat::from_extension(
        JSON_EXTENSION,
    )
    .expect("facade I/O owner should accept JSON report exports");

    assert_eq!(
        format,
        seaglass_validation::io_owner::validation_export::ExportFormat::Json,
    );
}

#[test]
fn validation_io_owner_rejects_unsupported_report_extension() {
    let result = seaglass_validation::io_owner::validation_export::ExportFormat::from_extension(
        UNKNOWN_EXTENSION,
    );

    assert!(result.is_err());
}

#[test]
fn validation_facade_duplicate_traits_are_allowlisted() {
    let allowlist = validation_duplicate_trait_allowlist();
    let sources = validation_facade_sources();

    assert_facade_trait_audit(&sources, &allowlist)
        .expect("validation facade duplicate trait audit should pass");
}

#[test]
fn unallowlisted_facade_trait_fails_audit() {
    let sources = [SourceFile {
        path: "facade.rs",
        source: "pub trait UnexpectedFacadeTrait {}",
    }];
    let allowlist = [];

    let error = assert_facade_trait_audit(&sources, &allowlist)
        .expect_err("unallowlisted facade traits must fail the audit");

    assert!(
        error.contains("UnexpectedFacadeTrait"),
        "audit error should name the unallowlisted trait: {error}"
    );
}

fn assert_format_converter<
    T: seaglass_validation_io::rule_export::format_converters::FormatConverter,
>() {
}

fn assert_to_advanced_rule<T: seaglass_validation_core::validation::converters::ToAdvancedRule>() {}

fn assert_to_advanced_rules<
    T: seaglass_validation_core::validation::converters::ToAdvancedRules,
>() {
}

#[derive(Clone, Copy)]
struct SourceFile {
    path: &'static str,
    source: &'static str,
}

#[derive(Clone, Copy)]
struct TraitAllowlistEntry {
    path: &'static str,
    trait_name: &'static str,
    owner_source: &'static str,
    reason: &'static str,
}

fn validation_facade_sources() -> Vec<SourceFile> {
    vec![
        SourceFile {
            path: "rule_export/format_converters/mod.rs",
            source: VALIDATION_FORMAT_CONVERTERS,
        },
        SourceFile {
            path: "validation/converters.rs",
            source: VALIDATION_CONVERTERS,
        },
    ]
}

fn validation_duplicate_trait_allowlist() -> Vec<TraitAllowlistEntry> {
    vec![
        TraitAllowlistEntry {
            path: "rule_export/format_converters/mod.rs",
            trait_name: "FormatConverter",
            owner_source: VALIDATION_IO_FORMAT_CONVERTERS,
            reason: "legacy facade maps facade export types and errors to validation-io",
        },
        TraitAllowlistEntry {
            path: "validation/converters.rs",
            trait_name: "ToAdvancedRule",
            owner_source: VALIDATION_CORE_CONVERTERS,
            reason: "legacy facade keeps historical validation structs until full type relocation",
        },
        TraitAllowlistEntry {
            path: "validation/converters.rs",
            trait_name: "ToAdvancedRules",
            owner_source: VALIDATION_CORE_CONVERTERS,
            reason: "legacy facade keeps historical validation structs until full type relocation",
        },
    ]
}

fn assert_facade_trait_audit(
    sources: &[SourceFile],
    allowlist: &[TraitAllowlistEntry],
) -> Result<(), String> {
    assert_allowlist_has_owner_traits(allowlist)?;

    let mut errors = Vec::new();
    for source in sources {
        let trait_names = declared_traits(source.source);
        for trait_name in trait_names {
            if !is_allowlisted(source.path, trait_name.as_str(), allowlist) {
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

fn assert_allowlist_has_owner_traits(allowlist: &[TraitAllowlistEntry]) -> Result<(), String> {
    for entry in allowlist {
        if entry.reason.trim().is_empty() {
            return Err(format!(
                "allowlist entry {} has no reason",
                entry.trait_name
            ));
        }
        if !source_declares_trait(entry.owner_source, entry.trait_name) {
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

fn source_declares_trait(source: &str, trait_name: &str) -> bool {
    declared_traits(source)
        .into_iter()
        .any(|declared| declared == trait_name)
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

fn is_allowlisted(path: &str, trait_name: &str, allowlist: &[TraitAllowlistEntry]) -> bool {
    allowlist
        .iter()
        .any(|entry| entry.path == path && entry.trait_name == trait_name)
}
