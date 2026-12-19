// Iterative JSON merge-patch, JSON containment, and JSON path parsing/querying helpers.

const MAX_JSON_MERGE_NODES: usize = 262_144;
const MAX_JSON_CONTAINS_STEPS: usize = 262_144;

/// Iterative RFC 7396 JSON Merge Patch without recursion.
fn json_merge_patch(
    root_target: serde_json::Value,
    root_patch: serde_json::Value,
) -> serde_json::Value {
    struct MergeFrame {
        key: String,
        target_obj: serde_json::Map<String, serde_json::Value>,
        remaining_patch: Vec<(String, serde_json::Value)>,
    }
    let mut stack: Vec<MergeFrame> = Vec::with_capacity(8);
    let mut pair_opt: Option<(serde_json::Value, serde_json::Value)> =
        Some((root_target, root_patch));
    let mut steps_count: usize = 0;
    'outer: while let Some((mut target, patch)) = pair_opt.take() {
        steps_count = steps_count.saturating_add(1);
        debug_assert!(steps_count <= MAX_JSON_MERGE_NODES);
        if steps_count > MAX_JSON_MERGE_NODES {
            return patch;
        }
        let mut merged = if let serde_json::Value::Object(patch_obj) = patch {
            let mut target_obj = if let serde_json::Value::Object(obj) = target.take() {
                obj
            } else {
                serde_json::Map::new()
            };
            let mut entries: Vec<(String, serde_json::Value)> = patch_obj.into_iter().collect();
            entries.reverse();
            while let Some((key, val)) = entries.pop() {
                if val.is_null() {
                    target_obj.remove(&key);
                } else {
                    let existing = target_obj.remove(&key).unwrap_or(serde_json::Value::Null);
                    stack.push(MergeFrame {
                        key,
                        target_obj,
                        remaining_patch: entries,
                    });
                    pair_opt = Some((existing, val));
                    continue 'outer;
                }
            }
            serde_json::Value::Object(target_obj)
        } else {
            patch
        };
        while let Some(mut frame) = stack.pop() {
            frame.target_obj.insert(frame.key, merged);
            while let Some((next_key, next_val)) = frame.remaining_patch.pop() {
                if next_val.is_null() {
                    frame.target_obj.remove(&next_key);
                } else {
                    let existing = frame
                        .target_obj
                        .remove(&next_key)
                        .unwrap_or(serde_json::Value::Null);
                    frame.key = next_key;
                    stack.push(frame);
                    pair_opt = Some((existing, next_val));
                    continue 'outer;
                }
            }
            merged = serde_json::Value::Object(frame.target_obj);
        }
        debug_assert_eq!(stack.len(), 0);
        return merged;
    }
    serde_json::Value::Null
}

struct JsonContainsBranch<'a> {
    pairs: Vec<(&'a serde_json::Value, &'a serde_json::Value)>,
}

struct JsonContainsStack<'a> {
    branches: Vec<JsonContainsBranch<'a>>,
}

fn push_json_contains_candidates<'a, I>(
    stack: &mut JsonContainsStack<'a>,
    conj: &[(&'a serde_json::Value, &'a serde_json::Value)],
    candidates: I,
    needle: &'a serde_json::Value,
) where
    I: IntoIterator<Item = &'a serde_json::Value>,
{
    for candidate in candidates {
        let mut pairs = Vec::with_capacity(conj.len().saturating_add(1));
        pairs.extend_from_slice(conj);
        pairs.push((candidate, needle));
        stack.branches.push(JsonContainsBranch { pairs });
    }
}

fn push_json_object_match<'a>(
    stack: &mut JsonContainsStack<'a>,
    conj: &[(&'a serde_json::Value, &'a serde_json::Value)],
    h_obj: &'a serde_json::Map<String, serde_json::Value>,
    n_obj: &'a serde_json::Map<String, serde_json::Value>,
) {
    let mut pairs = Vec::with_capacity(conj.len().saturating_add(n_obj.len()));
    pairs.extend_from_slice(conj);
    for (key, val) in n_obj {
        let Some(candidate) = h_obj.get(key) else {
            return;
        };
        pairs.push((candidate, val));
    }
    stack.branches.push(JsonContainsBranch { pairs });
}

/// Iterative JSON containment check (DuckDB `JSON_CONTAINS` semantics) without recursion.
fn json_contains(root_haystack: &serde_json::Value, root_needle: &serde_json::Value) -> bool {
    let mut stack = JsonContainsStack {
        branches: Vec::with_capacity(8),
    };
    stack.branches.push(JsonContainsBranch {
        pairs: vec![(root_haystack, root_needle)],
    });
    let mut step_count: usize = 0;
    while let Some(mut branch) = stack.branches.pop() {
        step_count = step_count.saturating_add(1);
        debug_assert!(step_count <= MAX_JSON_CONTAINS_STEPS);
        if step_count > MAX_JSON_CONTAINS_STEPS {
            return false;
        }
        let Some((haystack, needle)) = branch.pairs.pop() else {
            return true;
        };
        if haystack == needle {
            stack.branches.push(branch);
            continue;
        }
        match (haystack, needle) {
            (serde_json::Value::Object(h_obj), serde_json::Value::Object(n_obj)) => {
                push_json_contains_candidates(&mut stack, &branch.pairs, h_obj.values(), needle);
                push_json_object_match(&mut stack, &branch.pairs, h_obj, n_obj);
            }
            (serde_json::Value::Array(h_arr), serde_json::Value::Array(n_arr)) => {
                let is_all_contained = n_arr.iter().all(|n_item| {
                    h_arr
                        .iter()
                        .any(|h_item| json_scalar_or_shallow_contains(h_item, n_item))
                });
                if is_all_contained {
                    stack.branches.push(branch);
                }
            }
            (serde_json::Value::Object(h_obj), other_needle) => {
                push_json_contains_candidates(
                    &mut stack,
                    &branch.pairs,
                    h_obj.values(),
                    other_needle,
                );
            }
            (serde_json::Value::Array(h_arr), other_needle) => {
                push_json_contains_candidates(
                    &mut stack,
                    &branch.pairs,
                    h_arr.iter(),
                    other_needle,
                );
            }
            _ => {}
        }
    }
    debug_assert_eq!(stack.branches.len(), 0);
    false
}

fn json_scalar_or_shallow_contains(
    haystack: &serde_json::Value,
    needle: &serde_json::Value,
) -> bool {
    if haystack == needle {
        return true;
    }
    let mut pending = Vec::with_capacity(4);
    pending.push(haystack);
    let mut visited_count: usize = 0;
    while let Some(node) = pending.pop() {
        visited_count = visited_count.saturating_add(1);
        debug_assert!(visited_count <= MAX_JSON_CONTAINS_STEPS);
        if visited_count > MAX_JSON_CONTAINS_STEPS {
            return false;
        }
        if node == needle {
            return true;
        }
        match (node, needle) {
            (serde_json::Value::Object(h_obj), serde_json::Value::Object(n_obj)) => {
                if n_obj.iter().all(|(k, v)| h_obj.get(k) == Some(v)) {
                    return true;
                }
                pending.extend(h_obj.values());
            }
            (serde_json::Value::Object(h_obj), _) => pending.extend(h_obj.values()),
            (serde_json::Value::Array(h_arr), _) => pending.extend(h_arr.iter()),
            _ => {}
        }
    }
    debug_assert_eq!(pending.len(), 0);
    false
}
