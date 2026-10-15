//! Shell-boundary ID minting helpers for the web app.
//!
//! These helpers intentionally live in `seaglass-web` so ambient/random ID
//! generation stays in the imperative shell. Shared core/viewmodel/layout code
//! should continue to receive finished IDs from callers.

use docking_layout::flexible_layout::NodeId;
use uuid::Uuid;

#[inline]
fn uuid_string() -> String {
    Uuid::new_v4().to_string()
}

#[inline]
fn short_uuid_segment() -> String {
    let uuid = Uuid::new_v4().simple().to_string();
    uuid[..8].to_string()
}

#[inline]
fn namespaced_node_id(prefix: &str) -> NodeId {
    NodeId::from_string(format!("{prefix}_{}", uuid_string()))
}

/// Mint a new flow node ID.
#[inline]
pub fn node_id() -> String {
    format!("node_{}", uuid_string())
}

/// Mint a duplicate-node ID while preserving the existing copy naming shape.
#[inline]
pub fn duplicated_node_id(source_id: &str) -> String {
    format!("{source_id}_copy_{}", short_uuid_segment())
}

/// Mint a validation rule ID.
#[inline]
pub fn validation_rule_id() -> String {
    uuid_string()
}

/// Mint a validation collection ID.
#[inline]
pub fn validation_collection_id() -> String {
    uuid_string()
}

/// Mint a flexible-docking zone ID.
#[inline]
pub fn docking_zone_id() -> NodeId {
    namespaced_node_id("zone")
}

/// Mint a flexible-docking split ID.
#[inline]
pub fn docking_split_id() -> NodeId {
    namespaced_node_id("split")
}

/// Mint a fresh zone/split pair for one docking operation.
#[inline]
pub fn docking_zone_and_split_ids() -> (NodeId, NodeId) {
    (docking_zone_id(), docking_split_id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_ids_keep_existing_prefix_and_uuid_shape() {
        let id = node_id();
        let suffix = id.strip_prefix("node_").expect("node prefix");
        Uuid::parse_str(suffix).expect("uuid suffix");
    }

    #[test]
    fn duplicated_node_ids_keep_copy_shape() {
        let id = duplicated_node_id("node_alpha");
        let suffix = id.strip_prefix("node_alpha_copy_").expect("copy prefix");
        assert_eq!(suffix.len(), 8);
        assert!(suffix.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn validation_ids_are_plain_uuids() {
        Uuid::parse_str(&validation_rule_id()).expect("rule uuid");
        Uuid::parse_str(&validation_collection_id()).expect("collection uuid");
    }

    #[test]
    fn docking_ids_keep_zone_and_split_namespaces() {
        let (zone_id, split_id) = docking_zone_and_split_ids();

        let zone_suffix = zone_id.0.strip_prefix("zone_").expect("zone prefix");
        let split_suffix = split_id.0.strip_prefix("split_").expect("split prefix");

        Uuid::parse_str(zone_suffix).expect("zone uuid");
        Uuid::parse_str(split_suffix).expect("split uuid");
        assert_ne!(zone_id.0, split_id.0);
    }

    #[test]
    fn random_id_generation_inventory_is_bounded_to_shell_helpers() {
        let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root");
        let mut matches = Vec::new();
        collect_random_id_matches(workspace_root, workspace_root, &mut matches);

        assert_eq!(
            matches,
            vec![
                "seaglass-web/src/ids.rs:12:Uuid::new_v4".to_string(),
                "seaglass-web/src/ids.rs:17:Uuid::new_v4".to_string(),
            ]
        );
    }

    #[test]
    fn inventory_skips_nonproduction_test_and_checker_sources() {
        assert!(should_skip_path(std::path::Path::new("scripts/check.rs")));
        assert!(should_skip_path(std::path::Path::new("crate/tests/id.rs")));
        assert!(!should_skip_path(std::path::Path::new("crate/src/lib.rs")));
    }

    fn collect_random_id_matches(
        workspace_root: &std::path::Path,
        current_dir: &std::path::Path,
        matches: &mut Vec<String>,
    ) {
        debug_assert!(workspace_root.is_dir());
        debug_assert!(current_dir.is_dir());
        let mut pending = vec![current_dir.to_path_buf()];
        while let Some(directory) = pending.pop() {
            let entries = std::fs::read_dir(&directory).expect("read workspace directory");
            for entry in entries {
                let entry = entry.expect("read directory entry");
                let path = entry.path();
                if should_skip_path(&path) {
                    continue;
                }
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                if path.extension().and_then(std::ffi::OsStr::to_str) == Some("rs") {
                    collect_file_random_id_matches(workspace_root, &path, matches);
                }
            }
        }
        matches.sort();
    }

    fn collect_file_random_id_matches(
        root: &std::path::Path,
        path: &std::path::Path,
        matches: &mut Vec<String>,
    ) {
        let source = std::fs::read_to_string(path).expect("read rust source");
        let production_source = source.split("#[cfg(test)]").next().unwrap_or(&source);
        for (index, line) in production_source.lines().enumerate() {
            if line.contains("Uuid::new_v4") {
                let relative = path.strip_prefix(root).expect("workspace relative path");
                matches.push(format!(
                    "{}:{}:Uuid::new_v4",
                    relative.display(),
                    index.saturating_add(1)
                ));
            }
        }
    }

    fn should_skip_path(path: &std::path::Path) -> bool {
        path.components().any(|component| {
            let name = component.as_os_str();
            name == "target"
                || name == "patches"
                || name == ".git"
                || name == ".direnv"
                || name == ".pi"
                || name == "scripts"
                || name == "tests"
        })
    }
}
