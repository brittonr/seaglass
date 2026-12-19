// UI-specific services for seaglass-web

pub mod app_bootstrap;
pub mod app_config_service;
pub mod app_idle_service;
pub mod app_readiness_snapshot_service;
pub mod app_state_snapshot_service;
pub mod browser_file_import;
pub mod browser_platform;
pub mod browser_shell;
pub mod clipboard_service;
pub mod collab;
pub mod debounce_service;
pub mod document_persistence;
pub mod e2e_state_reset_service;
#[cfg(target_arch = "wasm32")]
pub mod global_keyboard_listener;

pub mod app_controller;
pub mod column;
pub mod command;
pub mod command_integration;
pub mod dom_event_service;
pub mod editor;
pub mod file_operations;
pub mod flexible_docking_service;
pub mod highlight_service;
pub mod history_navigation_service;
pub mod hybrid;
pub mod keyboard;
pub mod keyboard_service;
pub mod template_service;
pub mod theme_service;

pub mod menu;
pub mod migration_service;
pub mod navigation_service;
pub mod nickel_edit_service;
pub mod nickelsync;
pub mod notification_service;
pub mod offload;
pub mod panel;
pub mod pipeline_save_service;
pub mod preset_storage_service;
pub mod processports;
pub mod state;
pub mod storage;
pub mod wasm_file_reader;

// Service facades — components call these instead of seaglass_core directly
pub mod download_facade;
pub mod file_import_service;
pub mod node_data_service;
pub mod sql_service;
pub mod transformation_registry_service;
