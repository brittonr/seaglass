//! Generate and display Nickel contracts for all registered transformations.
//! Useful as a reference when writing .ncl pipeline files.

use seaglass_registry_model::metadata::{
    parameters::ParameterType, transform::TransformationMetadata,
};

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;
type Metadata = TransformationMetadata;

/// Imperative shell: handles the contracts subcommand.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    seaglass_runtime::export::try_init_transformations().map_err(|error| {
        Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Registry,
            reason: error.to_string(),
        }
    })?;

    let metadata = seaglass_transformations::registry::list_transformations().map_err(|error| {
        Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Registry,
            reason: format!("Failed to list transformations: {error}"),
        }
    })?;

    if metadata.is_empty() {
        println!("No transformations registered.");
        return Ok(());
    }

    if matches.get_flag("json") {
        let name = matches
            .get_one::<String>("transformation")
            .map(String::as_str);
        println!("{}", contracts_json(name, &metadata)?);
        return Ok(());
    }
    let transform_name = matches.get_one::<String>("transformation");
    // An empty `contracts ''` is an unknown name; it used to trip a debug assertion.
    debug_assert!(metadata.iter().all(|item| !item.name.is_empty()));

    match transform_name {
        Some(name) => print_single(name, &metadata),
        None => print_all(&metadata, matches.get_flag("nickel")),
    }
}

/// Functional core: parameter contracts for registry and executor-managed transforms.
pub(crate) fn contracts_json(name: Option<&str>, metadata: &[Metadata]) -> Result<String> {
    use crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS;
    debug_assert_ne!(EXECUTOR_MANAGED_TRANSFORMS.len(), 0);

    let mut entries = Vec::with_capacity(
        metadata
            .len()
            .saturating_add(EXECUTOR_MANAGED_TRANSFORMS.len()),
    );
    for item in metadata {
        entries.push(serde_json::json!({
            "name": item.name,
            "source": "registry",
            "parameters": item.parameters.iter().map(|param| serde_json::json!({
                "name": param.name,
                "type": format_param_type(&param.param_type),
                "required": param.required,
                "default": param.default_value,
                "description": param.description,
            })).collect::<Vec<_>>(),
        }));
    }
    for transform in EXECUTOR_MANAGED_TRANSFORMS {
        entries.push(serde_json::json!({
            "name": transform.name,
            "source": "executor_managed",
            "column_hint": transform.column_hint,
            "parameters": transform.parameters.iter().map(|(name, kind, required)| serde_json::json!({
                "name": name,
                "type": kind,
                "required": required,
            })).collect::<Vec<_>>(),
        }));
    }
    if let Some(name) = name {
        entries.retain(|entry| entry.get("name").and_then(serde_json::Value::as_str) == Some(name));
        if entries.is_empty() {
            let names = metadata
                .iter()
                .map(|item| item.name.as_str())
                .chain(EXECUTOR_MANAGED_TRANSFORMS.iter().map(|spec| spec.name));
            let suggestion = seaglass_registry_model::suggest::closest_name(name, names);
            let hint = suggestion
                .map(|known| format!("; did you mean '{known}'?"))
                .unwrap_or_default();
            return Err(Error::InvalidArguments {
                message: format!(
                    "Unknown transformation '{name}'{hint} Run 'seaglass-cli list-transformations' to see available types."
                ),
            });
        }
    }
    entries.sort_by(|left, right| {
        left.get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .cmp(
                right
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default(),
            )
    });
    debug_assert!(name.is_none() || entries.len() == 1);
    Ok(serde_json::to_string_pretty(&entries)?)
}

/// Print the Nickel contract for a single transformation type.
fn print_single(name: &str, metadata: &[Metadata]) -> Result<()> {
    debug_assert_ne!(name, "");
    if let Some(contract) = executor_managed_contract_source(name) {
        debug_assert_ne!(contract, "");
        println!("{contract}");
        return Ok(());
    }
    match seaglass_config_nickel::contract_gen::transformation_contract_source(name, metadata) {
        Some(contract) => {
            if let Some(item) = metadata.iter().find(|item| item.name == name) {
                print!("{}", contract_comment(item));
            }
            println!("{contract}");
            Ok(())
        }
        None => {
            let mut available: Vec<String> =
                metadata.iter().map(|item| item.name.clone()).collect();
            available.extend(
                crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS
                    .iter()
                    .map(|spec| spec.name.to_string()),
            );
            let suggestion = seaglass_registry_model::suggest::closest_name(
                name,
                available.iter().map(String::as_str),
            );
            let hint = suggestion
                .map(|known| format!("; did you mean '{known}'?"))
                .unwrap_or_default();
            Err(Error::InvalidArguments {
                message: format!(
                    "Unknown transformation '{name}'{hint} Run 'seaglass-cli list-transformations' to see available types."
                ),
            })
        }
    }
}

/// Nickel comment lines describing a registry transformation and its examples, printed
/// above its contract so the output stays valid Nickel.
fn contract_comment(item: &Metadata) -> String {
    debug_assert_ne!(item.name, "");
    let mut comment = String::new();
    let description = item.description.trim();
    if !description.is_empty() {
        comment.push_str(&format!("# {}: {description}\n", item.name));
    }
    for example in &item.examples {
        let mut params: Vec<String> = example
            .params
            .iter()
            .map(|(key, value)| format!("{key} = {value:?}"))
            .collect();
        params.sort();
        let params = if params.is_empty() {
            String::new()
        } else {
            format!(" with {{ {} }}", params.join(", "))
        };
        let note = example
            .description
            .as_deref()
            .map(|text| format!(" ({text})"))
            .unwrap_or_default();
        comment.push_str(&format!(
            "# Example{params}: {:?} -> {:?}{note}\n",
            example.input, example.output
        ));
    }
    debug_assert!(comment.is_empty() || comment.starts_with('#'));
    comment
}

/// Nickel contract for an executor-managed transform, or `None` when the name
/// belongs to the registry.
///
/// Registry contracts are generated from typed parameter metadata. The
/// executor-managed catalog declares prose types, so its contract enforces the
/// parameter names (required unless marked optional) without inventing Nickel
/// annotations the catalog cannot express.
fn executor_managed_contract_source(name: &str) -> Option<String> {
    use crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS;
    debug_assert_ne!(EXECUTOR_MANAGED_TRANSFORMS.len(), 0);

    let spec = EXECUTOR_MANAGED_TRANSFORMS
        .iter()
        .find(|spec| spec.name == name)?;
    let mut contract = String::new();
    contract.push_str(&format!(
        "# Contract for {} (executor-managed; {})\n",
        spec.name, spec.column_hint
    ));
    contract.push_str("{\n  params | {\n");
    if spec.name == "ConditionalSplit" {
        // `ConditionalSplit` reads `params.condition` or `params.where_clause`; a record
        // contract cannot require one of two fields, and `validate` refuses a split with
        // neither, so the helper marks both optional.
        contract.push_str("    condition | optional,\n");
        contract.push_str("    where_clause | optional,\n");
        contract.push_str("    label_matched | optional,\n");
        contract.push_str("    label_unmatched | optional,\n");
        contract.push_str("  },\n  ..\n}");
        return Some(contract);
    }
    for (param, _type_str, required) in spec.parameters {
        if *required {
            contract.push_str(&format!("    {param},\n"));
        } else {
            contract.push_str(&format!("    {param} | optional,\n"));
        }
    }
    contract.push_str("  },\n  ..\n}");
    debug_assert_ne!(contract, "");
    Some(contract)
}

/// Print contracts for all transformations.
fn print_all(metadata: &[Metadata], nickel_format: bool) -> Result<()> {
    debug_assert!(metadata.iter().all(|item| !item.name.is_empty()));

    if nickel_format {
        let contracts = seaglass_config_nickel::contract_gen::generate_all_contracts(metadata);
        println!(
            "# Generated Nickel contracts for {} registry transformations.",
            metadata.len()
        );
        println!(
            "# Executor-managed transforms are not registry contracts; print theirs one at a time:"
        );
        println!("#   seaglass-cli contracts RenameColumn");
        println!("# Each entry maps a transformation type to its params contract; apply it to a");
        println!("# transformation record to check its params where the record is written:");
        println!("#");
        println!("#   let C = import \"transformation_contracts.ncl\" in");
        println!("#   {{ \"type\" = \"Round\", column = \"price\", params = {{ decimals = \"1\" }} }} | C.Round");
        println!();
        println!("{contracts}");
    } else {
        println!(
            "Transformation Parameter Contracts ({} registry transformations, plus {} executor-managed)\n",
            metadata.len(),
            crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS.len()
        );

        let mut sorted = metadata.to_vec();
        sorted.sort_by(|a, b| a.name.cmp(&b.name));

        for meta in &sorted {
            println!("{}:", meta.name);
            if meta.parameters.is_empty() {
                println!("  (no parameters)\n");
                continue;
            }
            for param in &meta.parameters {
                let required = if param.required {
                    "required"
                } else {
                    "optional"
                };
                let type_str = format_param_type(&param.param_type);
                let default_str = param
                    .default_value
                    .as_ref()
                    .filter(|_| !param.required)
                    .map(|default| format!(" (default: {default})"))
                    .unwrap_or_default();
                // Descriptions carry format rules the type vocabulary cannot express,
                // such as a JSON string array encoded in a String parameter.
                let description_str = if param.description.trim().is_empty() {
                    String::new()
                } else {
                    format!(" - {}", param.description.trim())
                };
                println!(
                    "  {} | {} | {}{}{}",
                    param.name, type_str, required, default_str, description_str
                );
            }
            println!();
        }

        print_executor_managed_contracts();
    }
    Ok(())
}

/// Print the contracts the executor owns outside the transformation registry.
///
/// These transforms are declared with `column = "*"` (except `RenameColumn`,
/// which names its source column) and take their work from `params`.
fn print_executor_managed_contracts() {
    use crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS;

    println!("Executor-managed transformations (declared outside the registry sweep)\n");
    for transform in EXECUTOR_MANAGED_TRANSFORMS {
        println!("{}: ({})", transform.name, transform.column_hint);
        for (param, type_str, required) in transform.parameters {
            let requirement = if *required { "required" } else { "optional" };
            println!("  {param} | {type_str} | {requirement}");
        }
        println!();
    }
}

/// Format a ParameterType for human-readable output.
fn format_param_type(pt: &ParameterType) -> String {
    match pt {
        ParameterType::String => "String".to_string(),
        ParameterType::Number { min, max } => {
            let bounds = format_bounds(
                min.map(|value| value.to_string()),
                max.map(|value| value.to_string()),
            );
            format!("Number{bounds}")
        }
        ParameterType::Integer { min, max } => {
            let bounds = format_bounds(
                min.map(|value| value.to_string()),
                max.map(|value| value.to_string()),
            );
            format!("Integer{bounds}")
        }
        ParameterType::Boolean => "Boolean".to_string(),
        ParameterType::Column => "Column".to_string(),
        ParameterType::Regex => "Regex".to_string(),
        ParameterType::DateFormat => "DateFormat".to_string(),
        ParameterType::Enum { options } => format!("Enum({})", options.join("|")),
    }
}

/// Format min/max bounds for display.
fn format_bounds(min: Option<String>, max: Option<String>) -> String {
    match (min, max) {
        (Some(lo), Some(hi)) => format!(" [{lo}..{hi}]"),
        (Some(lo), None) => format!(" [{lo}..]"),
        (None, Some(hi)) => format!(" [..{hi}]"),
        (None, None) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN_VALUE: f64 = 1.0;
    const MAX_VALUE: f64 = 9.0;

    #[test]
    fn executor_managed_contract_marks_optional_parameters() {
        let contract =
            executor_managed_contract_source("Export").expect("Export is executor-managed");

        assert!(contract.contains("    output_path,\n"));
        assert!(contract.contains("    csv_delimiter | optional,\n"));
        assert!(contract.contains("    overwrite | optional,\n"));
    }

    #[test]
    fn every_executor_managed_contract_lists_its_required_parameters() {
        // The contracts are hand-written beside the executor-managed catalog, so a parameter
        // that the executor requires must stay required here.
        for (name, required) in [
            ("Export", &["output_path"][..]),
            ("RenameColumn", &["new_name"]),
            ("RemoveColumn", &["columns"]),
            ("ReorderColumns", &["column_order"]),
        ] {
            let contract = executor_managed_contract_source(name)
                .unwrap_or_else(|| panic!("{name} is executor-managed"));
            for parameter in required {
                assert!(
                    contract.contains(&format!("    {parameter},\n")),
                    "{name} must list {parameter} as required: {contract}"
                );
            }
        }

        // A split names its predicate as `condition` or `where_clause`; a record contract
        // cannot require one of two fields, and `contract_violations` refuses neither.
        let split = executor_managed_contract_source("ConditionalSplit")
            .expect("ConditionalSplit is executor-managed");
        for field in [
            "condition",
            "where_clause",
            "label_matched",
            "label_unmatched",
        ] {
            assert!(
                split.contains(&format!("    {field} | optional,\n")),
                "the split contract must accept {field}: {split}"
            );
        }
    }

    #[test]
    fn registry_names_have_no_executor_managed_contract() {
        assert_eq!(executor_managed_contract_source("Trim"), None);
        assert_eq!(executor_managed_contract_source("NotATransform"), None);
    }

    #[test]
    fn format_param_type_accepts_registry_model_number_bounds() {
        let formatted = format_param_type(&ParameterType::Number {
            min: Some(MIN_VALUE),
            max: Some(MAX_VALUE),
        });

        assert_eq!(formatted, "Number [1..9]");
    }

    #[test]
    fn format_param_type_rejects_empty_enum_options_to_empty_list_display() {
        let formatted = format_param_type(&ParameterType::Enum {
            options: Vec::new(),
        });

        assert_eq!(formatted, "Enum()");
    }
    #[test]
    fn json_contracts_include_registry_and_executor_managed_parameters() {
        let value = contracts_json(None, &[]).expect("serialize contracts");
        let parsed: serde_json::Value = serde_json::from_str(&value).expect("valid JSON");
        let entries = parsed.as_array().expect("array");
        assert!(entries
            .iter()
            .any(|entry| entry["source"] == "executor_managed"));
        assert!(entries
            .iter()
            .all(|entry| entry.get("parameters").is_some()));
        assert!(entries.windows(2).all(|pair| {
            pair[0]["name"].as_str().unwrap_or_default()
                <= pair[1]["name"].as_str().unwrap_or_default()
        }));
    }

    #[test]
    fn json_contracts_can_select_one_transformation() {
        let value = contracts_json(Some("Export"), &[]).expect("serialize one contract");
        let parsed: serde_json::Value = serde_json::from_str(&value).expect("valid JSON");
        let entries = parsed.as_array().expect("array");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["name"], "Export");
        assert_eq!(entries[0]["source"], "executor_managed");
        assert!(contracts_json(Some("NoSuchTransform"), &[]).is_err());
    }
}
