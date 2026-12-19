//! Imperative shell: the `list-sql-functions` command.

type Result<T> = crate::cli::errors::Result<T>;

/// Functional core: catalog rows `(name, argument count, description)` sorted by name,
/// keeping those whose name or description contains `filter` (case-insensitive).
pub(crate) fn sql_function_rows(filter: Option<&str>) -> Vec<(String, usize, String)> {
    let needle = filter.map(str::to_lowercase);
    debug_assert!(needle
        .as_deref()
        .is_none_or(|s| !s.chars().any(char::is_uppercase)));
    let mut rows: Vec<(String, usize, String)> = seaglass_sql::function_registry::all_functions()
        .into_values()
        .filter(|signature| {
            needle.as_deref().is_none_or(|needle| {
                signature.name.to_lowercase().contains(needle)
                    || signature.description.to_lowercase().contains(needle)
            })
        })
        .map(|signature| {
            (
                signature.name.to_uppercase(),
                signature.arg_count,
                signature.description,
            )
        })
        .collect();
    rows.sort();
    debug_assert!(rows.windows(2).all(|pair| pair[0].0 <= pair[1].0));
    rows
}

pub(crate) fn sql_function_json(rows: &[(String, usize, String)]) -> Result<String> {
    let values = rows
        .iter()
        .map(|(name, arg_count, description)| {
            serde_json::json!({
                "name": name,
                "arg_count": arg_count,
                "description": description,
            })
        })
        .collect::<Vec<_>>();
    Ok(serde_json::to_string_pretty(&values)?)
}

/// Imperative shell: print the catalog as an aligned table or JSON.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    debug_assert!(matches.ids().count() <= 8);
    let filter = matches.get_one::<String>("filter").map(String::as_str);
    let rows = sql_function_rows(filter);
    if matches.get_flag("json") {
        println!("{}", sql_function_json(&rows)?);
        return Ok(());
    }
    let width = rows
        .iter()
        .map(|(name, _, _)| name.len())
        .max()
        .unwrap_or(0);
    for (name, arg_count, description) in &rows {
        println!("{name:<width$}  {arg_count:>2} arg(s)  {description}");
    }
    debug_assert!(rows.is_empty() || width > 0);
    match filter {
        Some(text) if rows.is_empty() => println!(
            "No SQL function matches '{}'",
            crate::cli::results::console::escape_control_chars(text)
        ),
        _ => println!("\n{} SQL functions", rows.len()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn rows_are_sorted_and_filtered_by_name_or_description() {
        let all = super::sql_function_rows(None);
        assert!(
            all.windows(2).all(|pair| pair[0].0 <= pair[1].0),
            "sorted by name"
        );
        let dates = super::sql_function_rows(Some("DATE_TRUNC"));
        assert!(
            dates.iter().any(|(name, _, _)| name == "DATE_TRUNC"),
            "{dates:?}"
        );
        assert!(dates.len() < all.len());
        assert_eq!(
            super::sql_function_rows(Some("no such function text")).len(),
            0
        );
    }

    #[test]
    fn json_rows_keep_names_arity_and_descriptions() {
        let rows = super::sql_function_rows(Some("DATE_TRUNC"));
        let value = super::sql_function_json(&rows).expect("serialize catalog");
        let parsed: serde_json::Value = serde_json::from_str(&value).expect("valid JSON");
        let entries = parsed.as_array().expect("array");
        assert_ne!(entries.len(), 0);
        assert!(entries
            .iter()
            .any(|entry| entry["name"] == "DATE_TRUNC" && entry["arg_count"].is_number()));
    }
}
