//! Provider-owned sample validation facts and optional Nickel loading shell.

/// Path to the sample validations Nickel file, relative to the project root.
const SAMPLE_VALIDATIONS_NCL: &str = "seaglass-config-nickel/src/configs/sample_validations.ncl";

#[derive(serde::Deserialize)]
struct SampleValidationsDoc {
    validations: Vec<SampleValidationDef>,
}

#[derive(serde::Deserialize)]
struct SampleValidationDef {
    name: String,
    condition: String,
    error_message: String,
    description: String,
    #[serde(rename = "mode")]
    _mode: String,
    tags: Vec<String>,
    color: Option<String>,
    index: u32,
}

/// Build the sample validation rules from Nickel when available.
///
/// The provider falls back to deterministic hardcoded facts when the Nickel
/// file cannot be loaded, preserving legacy WASM and test behavior.
pub fn build_sample_validations() -> Vec<seaglass_types::pipeline::validation_item::Validation> {
    if let Some(validations) = try_load_from_nickel() {
        return validations;
    }

    build_hardcoded_validations()
}

pub fn build_hardcoded_validations() -> Vec<seaglass_types::pipeline::validation_item::Validation> {
    crate::facts::hardcoded_validations()
        .iter()
        .map(validation_from_fact)
        .collect()
}

pub fn load_sample_validations_from_path(
    path: &std::path::Path,
) -> Result<
    Vec<seaglass_types::pipeline::validation_item::Validation>,
    seaglass_config_nickel::NickelError,
> {
    debug_assert!(!path.as_os_str().is_empty());
    let doc: SampleValidationsDoc = seaglass_config_nickel::evaluate_file(path)?;
    Ok(validations_from_defs(doc.validations))
}

fn validations_from_defs(
    defs: Vec<SampleValidationDef>,
) -> Vec<seaglass_types::pipeline::validation_item::Validation> {
    defs.into_iter().map(validation_from_def).collect()
}

pub fn validation_from_fact(
    fact: &crate::facts::SampleValidationFact,
) -> seaglass_types::pipeline::validation_item::Validation {
    let mut validation = seaglass_types::pipeline::validation_item::Validation::new(
        fact.name,
        fact.condition,
        fact.error_message,
    )
    .with_description(fact.description)
    .with_mode(seaglass_types::validation::ValidationMode::Warn)
    .with_index(fact.index);
    for tag in fact.tags {
        validation = validation.with_tag(tag);
    }
    if let Some(color) = fact.color {
        validation = validation.with_color(color);
    }
    validation
}

fn try_load_from_nickel() -> Option<Vec<seaglass_types::pipeline::validation_item::Validation>> {
    debug_assert!(!SAMPLE_VALIDATIONS_NCL.is_empty());
    let path = sample_validations_path()?;
    load_sample_validations_from_path(&path).ok()
}

fn sample_validations_path() -> Option<std::path::PathBuf> {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let project_root = manifest_dir.parent()?;
    let path = project_root.join(SAMPLE_VALIDATIONS_NCL);
    path.exists().then_some(path)
}

fn validation_from_def(
    def: SampleValidationDef,
) -> seaglass_types::pipeline::validation_item::Validation {
    let mut validation = seaglass_types::pipeline::validation_item::Validation::new(
        &def.name,
        &def.condition,
        &def.error_message,
    )
    .with_description(&def.description)
    .with_mode(seaglass_types::validation::ValidationMode::Warn)
    .with_index(def.index);
    for tag in &def.tags {
        validation = validation.with_tag(tag);
    }
    if let Some(color) = &def.color {
        validation = validation.with_color(color);
    }
    validation
}
