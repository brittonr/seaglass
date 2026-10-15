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
            node_id: "registry".to_string(),
            reason: error.to_string(),
        }
    })?;

    let metadata = seaglass_transformations::registry::list_transformations().map_err(|error| {
        Error::ExecutionFailure {
            node_id: "registry".to_string(),
            reason: format!("Failed to list transformations: {error}"),
        }
    })?;

    if metadata.is_empty() {
        println!("No transformations registered.");
        return Ok(());
    }

    let transform_name = matches.get_one::<String>("transformation");
    debug_assert!(transform_name.is_none_or(|name| !name.is_empty()));
    debug_assert!(metadata.iter().all(|item| !item.name.is_empty()));

    match transform_name {
        Some(name) => print_single(name, &metadata),
        None => print_all(&metadata, matches.get_flag("nickel")),
    }
}

/// Print the Nickel contract for a single transformation type.
fn print_single(name: &str, metadata: &[Metadata]) -> Result<()> {
    match seaglass_config_nickel::contract_gen::transformation_contract_source(name, metadata) {
        Some(contract) => {
            println!("{contract}");
            Ok(())
        }
        None => Err(Error::InvalidArguments {
            message: format!(
                "Unknown transformation '{name}'. Run 'cli list-transformations' to see available types."
            ),
        }),
    }
}

/// Print contracts for all transformations.
fn print_all(metadata: &[Metadata], nickel_format: bool) -> Result<()> {
    debug_assert!(metadata.iter().all(|item| !item.name.is_empty()));

    if nickel_format {
        let contracts = seaglass_config_nickel::contract_gen::generate_all_contracts(metadata);
        println!(
            "# Generated Nickel contracts for all {} transformations.",
            metadata.len()
        );
        println!("# Each entry maps a transformation type to its params contract.");
        println!("#");
        println!("# Usage in pipeline .ncl files:");
        println!("#   let C = import \"transformation_contracts.ncl\" in ...");
        println!();
        println!("{contracts}");
    } else {
        println!(
            "Transformation Parameter Contracts ({} transformations)\n",
            metadata.len()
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
                    .map(|default| format!(" (default: {default})"))
                    .unwrap_or_default();
                println!(
                    "  {} | {} | {}{}",
                    param.name, type_str, required, default_str
                );
            }
            println!();
        }
    }
    Ok(())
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
}
