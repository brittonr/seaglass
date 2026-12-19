//! CSV dialect facts shared by the payload planner and the runtime sink.

use super::escape_csv_formula_field;
use std::collections::HashMap;

/// The first header whose escaped form repeats an earlier one, with both names.
///
/// Callers that show the diagnostic to the operator who owns the headers may name them;
/// the download payload does not, because its headers can be sensitive.
pub fn csv_escaped_header_collision_names<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Option<(u64, String, String)> {
    let names: Vec<&str> = names.into_iter().collect();
    let mut emitted: HashMap<String, String> = HashMap::with_capacity(names.len());
    for (index, name) in (0_u64..).zip(names) {
        let escaped = escape_csv_formula_field(name).into_owned();
        if let Some(earlier) = emitted.get(&escaped) {
            return Some((index, earlier.clone(), name.to_string()));
        }
        emitted.insert(escaped, name.to_string());
    }
    None
}

/// The first header whose escaped form repeats an earlier one.
pub fn csv_escaped_header_collision<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<u64> {
    csv_escaped_header_collision_names(names).map(|(index, _, _)| index)
}
