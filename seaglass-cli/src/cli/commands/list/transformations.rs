use seaglass_registry_model::metadata::transform::{
    TransformationCategory, TransformationMetadata,
};

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;
type Metadata = TransformationMetadata;

/// Maximum transformation name length for aligned output formatting.
/// Chosen to accommodate most transformation names while maintaining readability.
const MAX_NAME_LEN: usize = 20;

/// Functional core: registry entries plus executor-managed entries as JSON values.
pub(crate) fn transformations_json(items: &[Metadata], filter: Option<&str>) -> Result<String> {
    use crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS;
    debug_assert_ne!(EXECUTOR_MANAGED_TRANSFORMS.len(), 0);

    let needle = filter.map(str::to_lowercase);
    let matches = |name: &str, description: &str| {
        needle.as_deref().is_none_or(|needle| {
            name.to_lowercase().contains(needle) || description.to_lowercase().contains(needle)
        })
    };
    let mut values = Vec::with_capacity(
        items
            .len()
            .saturating_add(EXECUTOR_MANAGED_TRANSFORMS.len()),
    );
    for item in items
        .iter()
        .filter(|item| matches(&item.name, &item.description))
    {
        let mut value = serde_json::to_value(item)?;
        if let serde_json::Value::Object(ref mut object) = value {
            object.insert(
                "source".to_string(),
                serde_json::Value::String("registry".to_string()),
            );
        }
        values.push(value);
    }
    for transform in EXECUTOR_MANAGED_TRANSFORMS
        .iter()
        .filter(|transform| matches(transform.name, transform.description))
    {
        values.push(serde_json::json!({
            "source": "executor_managed",
            "name": transform.name,
            "description": transform.description,
            "parameters": transform.parameters.iter().map(|(name, kind, required)| serde_json::json!({
                "name": name,
                "type": kind,
                "required": required,
            })).collect::<Vec<_>>(),
        }));
    }
    values.sort_by(|left, right| {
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
    debug_assert!(
        values.len()
            <= items
                .len()
                .saturating_add(EXECUTOR_MANAGED_TRANSFORMS.len())
    );
    Ok(serde_json::to_string_pretty(&values)?)
}

/// Imperative shell: handles the list-transformations command, printing results to stdout.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    debug_assert!(matches.ids().count() <= 8);
    seaglass_runtime::export::try_init_transformations().map_err(|error| {
        Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Registry,
            reason: error.to_string(),
        }
    })?;
    let filter = matches.get_one::<String>("filter").map(String::as_str);
    let items = filter_items(load_items()?, filter);
    if matches.get_flag("json") {
        println!("{}", transformations_json(&items, filter)?);
        return Ok(());
    }
    if items.is_empty() && !executor_managed_matches(filter) {
        match filter {
            Some(text) => println!(
                "No transformation matches '{}'",
                crate::cli::results::console::escape_control_chars(text)
            ),
            None => println!("No transformations registered."),
        }
        return Ok(());
    }
    let items_by_category = group_by_category(items);
    debug_assert!(!items_by_category.is_empty() || executor_managed_matches(filter));

    println!("Available Transformations\n");
    for (category, transforms) in &items_by_category {
        print_category(category, transforms);
    }

    print_executor_managed(filter);
    print_summary(&items_by_category, filter);
    Ok(())
}

/// Imperative shell: list transformations the registry does not hold.
fn print_executor_managed(filter: Option<&str>) {
    use crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS;
    debug_assert_ne!(EXECUTOR_MANAGED_TRANSFORMS.len(), 0);
    debug_assert!(MAX_NAME_LEN > 0);

    println!("Executor-Managed Transformations:");
    println!("----------------------------");
    /// The executor-managed transformation whose predicate has a `where_clause` alias.
    const SPLIT_TRANSFORM: &str = "ConditionalSplit";
    for transform in EXECUTOR_MANAGED_TRANSFORMS {
        if !transform_matches(transform.name, transform.description, filter) {
            continue;
        }
        println!(
            "  {:<MAX_NAME_LEN$} - {}",
            transform.name, transform.description
        );
        let mut groups = Vec::new();
        let required = transform
            .parameters
            .iter()
            .filter(|(_, _, required)| *required)
            .map(|(name, _, _)| *name)
            .collect::<Vec<_>>();
        if !required.is_empty() {
            let mut required_label = required.join(", ");
            // A split names its predicate as `condition` or `params.where_clause`; the list
            // prints parameter names, so name the alias beside the required one.
            if transform.name == SPLIT_TRANSFORM {
                required_label.push_str(" (or where_clause)");
            }
            groups.push(format!("required: {required_label}"));
        }
        let optional = transform
            .parameters
            .iter()
            .filter(|(_, _, required)| !*required)
            .map(|(name, _, _)| *name)
            .collect::<Vec<_>>();
        if !optional.is_empty() {
            groups.push(format!("optional: {}", optional.join(", ")));
        }
        if !groups.is_empty() {
            println!(
                "                               Parameters: {}",
                groups.join("; ")
            );
        }
    }
    println!();
}

fn transform_matches(name: &str, description: &str, filter: Option<&str>) -> bool {
    let Some(needle) = filter.map(str::to_lowercase) else {
        return true;
    };
    name.to_lowercase().contains(&needle) || description.to_lowercase().contains(&needle)
}

fn filter_items(items: Vec<Metadata>, filter: Option<&str>) -> Vec<Metadata> {
    items
        .into_iter()
        .filter(|item| transform_matches(&item.name, &item.description, filter))
        .collect()
}

fn executor_managed_matches(filter: Option<&str>) -> bool {
    crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS
        .iter()
        .any(|transform| transform_matches(transform.name, transform.description, filter))
}

fn load_items() -> Result<Vec<Metadata>> {
    seaglass_transformations::registry::list_transformations().map_err(|error| {
        Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Registry,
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
    debug_assert_ne!(item.name, "");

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

fn print_summary(
    items_by_category: &std::collections::BTreeMap<String, Vec<Metadata>>,
    filter: Option<&str>,
) {
    let total_count = items_by_category.values().map(Vec::len).sum::<usize>();
    println!(
        "Total: {} registry transformations across {} categories, plus {} executor-managed",
        total_count,
        items_by_category.len(),
        crate::cli::commands::executor_managed::EXECUTOR_MANAGED_TRANSFORMS
            .iter()
            .filter(|transform| transform_matches(transform.name, transform.description, filter))
            .count()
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
    #[test]
    fn json_includes_registry_and_executor_managed_sources() {
        let value = transformations_json(&[], None).expect("serialize transformations");
        let parsed: serde_json::Value = serde_json::from_str(&value).expect("valid JSON");
        let entries = parsed.as_array().expect("array");
        assert_ne!(entries.len(), 0);
        assert!(entries.iter().all(|entry| entry.get("source").is_some()));
        assert!(entries
            .iter()
            .any(|entry| entry["source"] == "executor_managed"));
        assert!(entries.windows(2).all(|pair| {
            pair[0]["name"].as_str().unwrap_or_default()
                <= pair[1]["name"].as_str().unwrap_or_default()
        }));
    }

    #[test]
    fn json_filter_keeps_matching_executor_managed_transforms() {
        let value =
            transformations_json(&[], Some("export")).expect("serialize filtered transforms");
        let parsed: serde_json::Value = serde_json::from_str(&value).expect("valid JSON");
        let entries = parsed.as_array().expect("array");
        assert!(entries.iter().any(|entry| entry["name"] == "Export"));
        assert!(entries.iter().all(|entry| entry["name"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase()
            .contains("export")
            || entry["description"]
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .contains("export")));
    }
}
