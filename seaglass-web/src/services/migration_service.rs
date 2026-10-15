//! Storage migration service for handling version upgrades

#![allow(dead_code)]
use crate::services::storage;
use tracing::{error, info};

/// Outcome of a migration operation
enum MigrationOutcome {
    Removed,
    NotNeeded,
    Failed(String),
}

/// Imperative shell: run all necessary storage migrations.
pub fn run_storage_migrations() {
    info!("Running migration: Remove legacy History data");

    match migrate_remove_history_data() {
        MigrationOutcome::Removed => {
            info!("Successfully removed legacy history_radio_data from storage");
        }
        MigrationOutcome::NotNeeded => {
            info!("No legacy history data found, skipping migration");
        }
        MigrationOutcome::Failed(e) => {
            error!("Failed to remove legacy history_radio_data: {}", e);
        }
    }
}

/// Imperative shell: remove legacy History data from storage.
/// This cleans up the old history_radio_data that's no longer used.
fn migrate_remove_history_data() -> MigrationOutcome {
    // Check if old history data exists
    if storage::get::<serde_json::Value>("history_radio_data").is_some() {
        // Old history data exists, remove it
        match storage::remove("history_radio_data") {
            Ok(_) => MigrationOutcome::Removed,
            Err(e) => MigrationOutcome::Failed(e.to_string()),
        }
    } else {
        MigrationOutcome::NotNeeded
    }
}

/// Imperative shell: check if migrations are needed.
pub fn needs_migration() -> bool {
    // Check if old history data exists
    storage::get::<serde_json::Value>("history_radio_data").is_some()
}
