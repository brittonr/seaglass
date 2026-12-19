//! "Did you mean" suggestions for mistyped transformation names.
//!
//! One rule for every surface that refuses an unknown transformation type (the
//! strict Nickel graph policy, pipeline validation, `contracts`, and the runtime
//! registries), so the same typo gets the same hint everywhere.

/// Letters of the typed name that buy one allowed edit.
const LETTERS_PER_EDIT: usize = 4;
/// Edits always allowed, so a short name can still match a one-letter typo.
const MIN_EDITS: usize = 1;
/// Edits never exceeded, so long names do not match unrelated ones.
const MAX_EDITS: usize = 3;

/// The candidate a mistyped `name` most likely meant: one that differs only in
/// letter case, otherwise the closest within the allowed edits (one per four
/// letters typed, between one and three). Ties go to the earliest candidate, so
/// pass candidates in a stable order (sorted) for a deterministic hint.
pub fn closest_name<'a, I>(name: &str, candidates: I) -> Option<&'a str>
where
    I: IntoIterator<Item = &'a str>,
{
    let typed = name.to_lowercase();
    let allowed_edits = (typed.chars().count() / LETTERS_PER_EDIT).clamp(MIN_EDITS, MAX_EDITS);
    let mut closest: Option<(usize, &str)> = None;
    for known in candidates {
        let distance = edit_distance([&typed, &known.to_lowercase()]);
        if distance <= allowed_edits && closest.is_none_or(|(best, _)| distance < best) {
            closest = Some((distance, known));
        }
    }
    closest.map(|(_, known)| known)
}

use alloc::vec::Vec;

/// Levenshtein distance between `[typed, known]`, counted in characters.
fn edit_distance([typed, known]: [&str; 2]) -> usize {
    let known_chars: Vec<char> = known.chars().collect();
    let mut previous: Vec<usize> = (0..=known_chars.len()).collect();
    let mut distance = known_chars.len();
    for (row, typed_char) in typed.chars().enumerate() {
        let mut left = row.saturating_add(1);
        let mut current = Vec::with_capacity(previous.len());
        current.push(left);
        for (pair, known_char) in previous.windows(2).zip(&known_chars) {
            if let [diagonal, above] = *pair {
                let substitution = diagonal.saturating_add(usize::from(typed_char != *known_char));
                left = substitution.min(above.saturating_add(1)).min(left.saturating_add(1));
                current.push(left);
            }
        }
        distance = left;
        previous = current;
    }
    distance
}

#[cfg(test)]
mod tests {
    use super::closest_name;

    const NAMES: [&str; 4] = ["Filter", "LowerCase", "Sort", "UpperCase"];

    #[test]
    fn case_only_and_small_typos_find_the_intended_name() {
        assert_eq!(closest_name("uppercase", NAMES), Some("UpperCase"));
        assert_eq!(closest_name("UperCase", NAMES), Some("UpperCase"));
        assert_eq!(closest_name("Srot", NAMES), None, "a transposition is two edits in four letters");
        assert_eq!(closest_name("Sotr", NAMES), None);
        assert_eq!(closest_name("Sor", NAMES), Some("Sort"));
    }

    #[test]
    fn distant_names_get_no_hint_and_ties_go_to_the_first_candidate() {
        assert_eq!(closest_name("Aggregate", NAMES), None);
        assert_eq!(closest_name("xCase", ["ACase", "BCase"]), Some("ACase"));
    }
}
