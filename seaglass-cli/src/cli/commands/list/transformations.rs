use seaglass_registry_model::metadata::transform::{
    TransformationCategory, TransformationMetadata,
};

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;
type Metadata = TransformationMetadata;

/// Maximum transformation name length for aligned output formatting.
/// Chosen to accommodate most transformation names while maintaining readability.
const MAX_NAME_LEN: usize = 20;

/// Imperative shell: handles the list-transformations command, printing results to stdout.
pub fn handle(_matches: &clap::ArgMatches) -> Result<()> {
    seaglass_runtime::export::try_init_transformations().map_err(|error| {
        Error::ExecutionFailure {
            node_id: "registry".to_string(),
            reason: error.to_string(),
        }
    })?;
    let items = load_items()?;
    let items_by_category = group_by_category(items);

    println!("Available Transformations\n");
    for (category, transforms) in &items_by_category {
        print_category(category, transforms);
    }

    print_summary(&items_by_category);
    Ok(())
}

fn load_items() -> Result<Vec<Metadata>> {
    seaglass_transformations::registry::list_transformations().map_err(|error| {
        Error::ExecutionFailure {
            node_id: "registry".to_string(),
            reason: format!("Failed to list transformations: {error}"),
        }
    })
}

fn group_by_category(items: Vec<Metadata>) -> std::collections::BTreeMap<String, Vec<Metadata>> {
    let mut items_by_category = std::collections::BTreeMap::new();

    for item in items {
        let category = category_name(&item.category).to_string();
        items_by_category
            .entry(category)
            .or_insert_with(Vec::new)
            .push(item);
    }

    items_by_category
}

fn category_name(category: &TransformationCategory) -> &str {
    match category {
        TransformationCategory::String => "String Transformations",
        TransformationCategory::Numeric => "Numeric Transformations",
        TransformationCategory::DateTime => "DateTime Transformations",
        TransformationCategory::Data => "Data Transformations",
        TransformationCategory::Conditional => "Conditional Transformations",
        TransformationCategory::Regex => "Regex Transformations",
        TransformationCategory::DataType => "Data Type Transformations",
        TransformationCategory::Custom(name) => name.as_str(),
    }
}

fn print_category(category: &str, items: &[Metadata]) {
    println!("{category}:");
    println!("{}", "-".repeat(category.len().saturating_add(1)));

    let mut sorted = items.to_vec();
    sorted.sort_by(|left, right| left.name.cmp(&right.name));

    for item in sorted {
        print_item(&item);
    }

    println!();
}

fn print_item(item: &Metadata) {
    let padding = " ".repeat(MAX_NAME_LEN.saturating_sub(item.name.len()));
    println!("  {}{}  - {}", item.name, padding, item.description);

    if let Some(parameter_info) = format_parameter_info(item) {
        println!(
            "    {}       Parameters: {}",
            " ".repeat(MAX_NAME_LEN),
            parameter_info
        );
    }
}

fn format_parameter_info(item: &Metadata) -> Option<String> {
    debug_assert!(!item.name.is_empty());

    if item.parameters.is_empty() {
        return None;
    }

    let required_params: Vec<_> = item
        .parameters
        .iter()
        .filter(|parameter| parameter.required)
        .map(|parameter| parameter.name.as_str())
        .collect();
    let optional_params: Vec<_> = item
        .parameters
        .iter()
        .filter(|parameter| !parameter.required)
        .map(|parameter| parameter.name.as_str())
        .collect();

    let mut parameter_groups = Vec::new();
    if !required_params.is_empty() {
        parameter_groups.push(format!("required: {}", required_params.join(", ")));
    }
    if !optional_params.is_empty() {
        parameter_groups.push(format!("optional: {}", optional_params.join(", ")));
    }
    if parameter_groups.is_empty() {
        return None;
    }

    Some(parameter_groups.join("; "))
}

fn print_summary(items_by_category: &std::collections::BTreeMap<String, Vec<Metadata>>) {
    let total_count = items_by_category.values().map(Vec::len).sum::<usize>();
    println!(
        "Total: {} transformations across {} categories",
        total_count,
        items_by_category.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUSTOM_CATEGORY_NAME: &str = "Custom Owner";

    #[test]
    fn category_name_accepts_registry_model_builtin_category() {
        assert_eq!(
            category_name(&TransformationCategory::String),
            "String Transformations"
        );
    }

    #[test]
    fn category_name_accepts_registry_model_custom_category() {
        let category = TransformationCategory::Custom(CUSTOM_CATEGORY_NAME.to_string());

        assert_eq!(category_name(&category), CUSTOM_CATEGORY_NAME);
    }

    #[test]
    fn format_parameter_info_rejects_empty_parameter_list() {
        let item = Metadata::new("NoParams", Vec::new());

        assert_eq!(format_parameter_info(&item), None);
    }
}
