const CATALOG_GENERATOR_ID: &str = "seaglass-schema-contract-catalog-v1";
const SOURCE_DIALECT_RUST_SERDE: &str = "rust-serde-dto";
const STRATEGY_INSPECTABLE_RECORD: &str = "inspectable-record";
const GENERATED_CONTRACT_PATH_PREFIX: &str = "seaglass-config-nickel/src/contracts/generated/";
const HAND_AUTHORED_EXCLUSION_OWNER: &str = "hand-authored-contract-owner";
const HAND_AUTHORED_EXCLUSION_REASON: &str =
    "hand-authored Seaglass contracts stay under explicit source owners";
const HAND_AUTHORED_EXCLUSIONS: &[&str] =
    &["pipeline", "mapping", "theme", "keybindings", "app-config"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SchemaCatalogFamily {
    pub key: &'static str,
    pub source_schema_owner: &'static str,
    pub source_schema_path: &'static str,
    pub source_schema_dialect: &'static str,
    pub generated_contract_path: &'static str,
    pub import_path: &'static str,
    pub root_type: &'static str,
    pub generation_strategy: &'static str,
    pub positive_fixture_paths: &'static [&'static str],
    pub negative_fixture_owner: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SchemaCatalogExclusion {
    pub key: &'static str,
    pub owner: &'static str,
    pub reason: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaCatalogValidationError {
    pub key: String,
    pub message: String,
}

pub fn selected_schema_catalog_families() -> Vec<SchemaCatalogFamily> {
    let mut families: Vec<SchemaCatalogFamily> = crate::derivation::CONTRACT_FAMILIES
        .iter()
        .map(schema_family_from_rust_derived)
        .collect();
    families.sort_by_key(|family| family.key);
    families
}

pub fn schema_catalog_exclusions() -> Vec<SchemaCatalogExclusion> {
    let mut exclusions: Vec<SchemaCatalogExclusion> = HAND_AUTHORED_EXCLUSIONS
        .iter()
        .map(|key| SchemaCatalogExclusion {
            key,
            owner: HAND_AUTHORED_EXCLUSION_OWNER,
            reason: HAND_AUTHORED_EXCLUSION_REASON,
        })
        .collect();
    exclusions.sort_by_key(|exclusion| exclusion.key);
    exclusions
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
pub fn validate_schema_catalog_family(
    family: &SchemaCatalogFamily,
) -> Result<(), SchemaCatalogValidationError> {
    for (field_name, value) in [
        ("key", family.key),
        ("source_schema_owner", family.source_schema_owner),
        ("source_schema_path", family.source_schema_path),
        ("source_schema_dialect", family.source_schema_dialect),
        ("generated_contract_path", family.generated_contract_path),
        ("import_path", family.import_path),
        ("root_type", family.root_type),
        ("generation_strategy", family.generation_strategy),
        ("negative_fixture_owner", family.negative_fixture_owner),
    ] {
        ensure_non_empty(
            value,
            FieldName(field_name),
            CatalogKey(family.key),
        )?;
    }

    if family.generation_strategy != STRATEGY_INSPECTABLE_RECORD {
        return Err(SchemaCatalogValidationError {
            key: family.key.to_string(),
            message: format!(
                "generation_strategy must be {STRATEGY_INSPECTABLE_RECORD}; got {}",
                family.generation_strategy
            ),
        });
    }

    if family.source_schema_dialect != SOURCE_DIALECT_RUST_SERDE {
        return Err(SchemaCatalogValidationError {
            key: family.key.to_string(),
            message: format!(
                "source_schema_dialect must be {SOURCE_DIALECT_RUST_SERDE}; got {}",
                family.source_schema_dialect
            ),
        });
    }

    if family.positive_fixture_paths.is_empty() {
        return Err(SchemaCatalogValidationError {
            key: family.key.to_string(),
            message: "positive_fixture_paths must not be empty".to_string(),
        });
    }

    Ok(())
}

pub fn validate_schema_catalog(
    families: &[SchemaCatalogFamily],
) -> Result<(), SchemaCatalogValidationError> {
    let mut previous_key: Option<&str> = None;
    for family in families {
        validate_schema_catalog_family(family)?;
        if let Some(previous) = previous_key {
            if previous >= family.key {
                return Err(SchemaCatalogValidationError {
                    key: family.key.to_string(),
                    message: format!("families must be sorted by unique key after {previous}"),
                });
            }
        }
        previous_key = Some(family.key);
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
pub fn render_schema_contract_catalog() -> String {
    let families = selected_schema_catalog_families();
    let validation = validate_schema_catalog(&families);
    assert!(
        validation.is_ok(),
        "static schema catalog families must be valid before rendering: {validation:?}"
    );
    let exclusions = schema_catalog_exclusions();

    let mut output = String::from("# Generated by seaglass-config-nickel schema catalog.\n");
    output.push_str("{\n");
    push_field(
        &mut output,
        Indent("  "),
        FieldName("generated_by"),
        CATALOG_GENERATOR_ID,
    );
    output.push_str("  families = {\n");
    for family in &families {
        push_family(&mut output, family);
    }
    output.push_str("  },\n");
    output.push_str("  exclusions = {\n");
    for exclusion in &exclusions {
        push_exclusion(&mut output, exclusion);
    }
    output.push_str("  },\n");
    output.push_str("}\n");
    output
}

fn schema_family_from_rust_derived(family: &crate::derivation::ContractFamily) -> SchemaCatalogFamily {
    SchemaCatalogFamily {
        key: family.id,
        source_schema_owner: "seaglass Rust/Serde DTOs",
        source_schema_path: family.rust_source_file,
        source_schema_dialect: SOURCE_DIALECT_RUST_SERDE,
        generated_contract_path: family.generated_contract_path,
        import_path: generated_contract_import_path(family.generated_contract_path),
        root_type: family.root_type,
        generation_strategy: STRATEGY_INSPECTABLE_RECORD,
        positive_fixture_paths: family.fixture_paths,
        negative_fixture_owner: "seaglass-config-nickel rust_derived_contracts tests",
    }
}

fn generated_contract_import_path(generated_contract_path: &'static str) -> &'static str {
    generated_contract_path
        .strip_prefix(GENERATED_CONTRACT_PATH_PREFIX)
        .unwrap_or(generated_contract_path)
}

#[derive(Clone, Copy)]
struct FieldName<'a>(&'a str);

#[derive(Clone, Copy)]
struct CatalogKey<'a>(&'a str);

#[derive(Clone, Copy)]
struct Indent<'a>(&'a str);

fn ensure_non_empty(
    value: &str,
    field_name: FieldName<'_>,
    key: CatalogKey<'_>,
) -> Result<(), SchemaCatalogValidationError> {
    if value.trim().is_empty() {
        return Err(SchemaCatalogValidationError {
            key: key.0.to_string(),
            message: format!("{} must not be empty", field_name.0),
        });
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn push_family(output: &mut String, family: &SchemaCatalogFamily) {
    output.push_str(&format!("    \"{}\" = {{\n", family.key));
    {
        let mut push = |key: &str, value: &str| {
            push_field(output, Indent("      "), FieldName(key), value);
        };
        push("source_schema_owner", family.source_schema_owner);
        push("source_schema_path", family.source_schema_path);
        push("source_schema_dialect", family.source_schema_dialect);
        push("generated_contract_path", family.generated_contract_path);
        push("import_path", family.import_path);
        push("root_type", family.root_type);
        push("generation_strategy", family.generation_strategy);
    }
    push_list(
        output,
        Indent("      "),
        FieldName("positive_fixture_paths"),
        family.positive_fixture_paths,
    );
    push_field(
        output,
        Indent("      "),
        FieldName("negative_fixture_owner"),
        family.negative_fixture_owner,
    );
    output.push_str("    },\n");
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn push_exclusion(output: &mut String, exclusion: &SchemaCatalogExclusion) {
    output.push_str(&format!("    \"{}\" = {{\n", exclusion.key));
    push_field(
        output,
        Indent("      "),
        FieldName("owner"),
        exclusion.owner,
    );
    push_field(
        output,
        Indent("      "),
        FieldName("reason"),
        exclusion.reason,
    );
    output.push_str("    },\n");
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn push_field(output: &mut String, indent: Indent<'_>, key: FieldName<'_>, value: &str) {
    output.push_str(indent.0);
    output.push_str(key.0);
    output.push_str(" = ");
    push_nickel_string(output, value);
    output.push_str(",\n");
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn push_list(
    output: &mut String,
    indent: Indent<'_>,
    key: FieldName<'_>,
    values: &[&str],
) {
    output.push_str(indent.0);
    output.push_str(key.0);
    output.push_str(" = [");
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            output.push_str(", ");
        }
        push_nickel_string(output, value);
    }
    output.push_str("],\n");
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn push_nickel_string(output: &mut String, value: &str) {
    output.push('"');
    for character in value.chars() {
        match character {
            '\\' => output.push_str("\\\\"),
            '"' => output.push_str("\\\""),
            '\n' => output.push_str("\\n"),
            _ => output.push(character),
        }
    }
    output.push('"');
}
