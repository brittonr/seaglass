//! Imperative shell: keyboard event handling and keybinding management.

#![allow(dead_code)]
// src/services/keyboard_service.rs
use dioxus::prelude::*;
use seaglass_ui_model::keybindings::{KeyBindings, KeyEvent, KeybindingsError, KeyboardAction};
use std::sync::{Arc, RwLock};
use thiserror::Error;

/// Errors that can occur in the keyboard service
#[derive(Error, Debug)]
pub enum KeyboardServiceError {
    #[error("Failed to load keybindings from file: {path}")]
    LoadError {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to parse keybindings: {0}")]
    ParseError(String),

    #[error("Failed to acquire lock on keybindings: {0}")]
    LockError(String),

    #[error("Failed to save keybindings: {0}")]
    SaveError(String),
}

/// Service for handling keyboard navigation with configurable key bindings
#[derive(Clone)]
pub struct KeyboardService {
    keybindings: Arc<RwLock<KeyBindings>>,
}

impl KeyboardService {
    /// Create a new keyboard service with default key bindings
    pub fn new() -> Self {
        Self {
            keybindings: Arc::new(RwLock::new(KeyBindings::from_constants())),
        }
    }

    /// Create a new keyboard service with custom key bindings
    pub fn with_keybindings(keybindings: KeyBindings) -> Self {
        Self {
            keybindings: Arc::new(RwLock::new(keybindings)),
        }
    }

    /// Load key bindings from a TOML file
    pub fn load_from_file(path: &str) -> Result<Self, KeyboardServiceError> {
        let keybindings = load_keybindings_from_file(path).map_err(|e| match e {
            KeybindingsError::FileReadError { path, source } => {
                KeyboardServiceError::LoadError { path, source }
            }
            KeybindingsError::ParseError(msg) => KeyboardServiceError::ParseError(msg),
            _ => KeyboardServiceError::LoadError {
                path: path.to_string(),
                source: std::io::Error::other(e.to_string()),
            },
        })?;
        Ok(Self::with_keybindings(keybindings))
    }

    /// Update key bindings
    pub fn update_keybindings(&self, keybindings: KeyBindings) -> Result<(), KeyboardServiceError> {
        let mut kb = self
            .keybindings
            .write()
            .map_err(|e| KeyboardServiceError::LockError(format!("write lock poisoned: {e}")))?;
        *kb = keybindings;
        Ok(())
    }

    /// Get the current key bindings
    pub fn get_keybindings(&self) -> Result<KeyBindings, KeyboardServiceError> {
        let kb = self
            .keybindings
            .read()
            .map_err(|e| KeyboardServiceError::LockError(format!("read lock poisoned: {e}")))?;
        Ok(kb.clone())
    }

    /// Convert Dioxus keyboard event to our KeyEvent
    pub fn dioxus_event_to_key_event(event: &KeyboardEvent) -> KeyEvent {
        KeyEvent::new(
            &event.key().to_string(),
            event.modifiers().ctrl(),
            event.modifiers().shift(),
            event.modifiers().alt(),
            event.modifiers().meta(),
        )
    }

    /// Get table action for a keyboard event
    pub fn get_table_action(&self, event: &KeyboardEvent) -> KeyboardAction {
        let key_event = Self::dioxus_event_to_key_event(event);

        if let Ok(keybindings) = self.keybindings.read() {
            let action = keybindings.get_table_action(&key_event);
            tracing::trace!(
                "KeyboardService: key_event={:?}, action={:?}",
                key_event,
                action
            );
            action
        } else {
            tracing::error!("KeyboardService: Failed to read keybindings");
            KeyboardAction::None
        }
    }

    /// Get header action for a keyboard event
    pub fn get_header_action(&self, event: &KeyboardEvent) -> KeyboardAction {
        let key_event = Self::dioxus_event_to_key_event(event);

        if let Ok(keybindings) = self.keybindings.read() {
            keybindings.get_header_action(&key_event)
        } else {
            KeyboardAction::None
        }
    }

    /// Get search action for a keyboard event
    pub fn get_search_action(&self, event: &KeyboardEvent) -> KeyboardAction {
        let key_event = Self::dioxus_event_to_key_event(event);

        if let Ok(keybindings) = self.keybindings.read() {
            keybindings.get_search_action(&key_event)
        } else {
            KeyboardAction::None
        }
    }

    /// Handle table navigation actions.
    /// Delegates to pure function in `seaglass_viewmodel::display::table_ops`.
    pub(crate) fn handle_table_navigation(
        &self,
        action: KeyboardAction,
        current_row: u64,
        current_col: u64,
        total_rows: u64,
        total_cols: u64,
    ) -> Option<(usize, usize)> {
        let (row, col) = seaglass_viewmodel::display::table_ops::navigate_table(
            action,
            current_row,
            current_col,
            total_rows,
            total_cols,
        )?;
        Some((usize::try_from(row).ok()?, usize::try_from(col).ok()?))
    }

    /// Handle header navigation actions.
    /// Delegates to pure function in `seaglass_viewmodel::display::table_ops`.
    pub(crate) fn handle_header_navigation(
        &self,
        action: KeyboardAction,
        current_col: u64,
        total_cols: u64,
    ) -> Option<usize> {
        let col = seaglass_viewmodel::display::table_ops::navigate_header(
            action,
            current_col,
            total_cols,
        )?;
        usize::try_from(col).ok()
    }

    /// Handle copy actions (returns content to copy).
    /// Delegates to pure function in `seaglass_viewmodel::display::table_ops`.
    pub(crate) fn handle_copy_action(
        &self,
        action: KeyboardAction,
        table_data: &[Vec<String>],
        row: Option<u64>,
        col: Option<u64>,
        multiple_selection: &[(u64, u64)],
    ) -> Option<String> {
        seaglass_viewmodel::display::table_ops::copy_table_content(
            action,
            table_data,
            row,
            col,
            multiple_selection,
        )
    }

    /// Search table data for a query string.
    /// Delegates to pure function in `seaglass_viewmodel::display::table_ops`.
    pub fn search_table_data(
        &self,
        table_data: &[Vec<String>],
        column_names: &[String],
        query: &str,
        case_sensitive: bool,
    ) -> Vec<(u64, u64, String)> {
        seaglass_viewmodel::display::table_ops::search_table_data(
            table_data,
            column_names,
            query,
            case_sensitive,
        )
    }

    /// Export keyboard shortcuts reference
    pub fn export_shortcuts_reference(&self) -> Option<String> {
        if let Ok(keybindings) = self.keybindings.read() {
            Some(keybindings.export_shortcuts_reference())
        } else {
            None
        }
    }
}

impl Default for KeyboardService {
    fn default() -> Self {
        Self::new()
    }
}

/// Hook for using keyboard service in Dioxus components
pub fn use_keyboard_service() -> KeyboardService {
    use_context::<KeyboardService>()
}

/// Provider component for keyboard service
#[component]
pub fn KeyboardServiceProvider(keybindings_path: Option<String>, children: Element) -> Element {
    let keyboard_service = if let Some(path) = keybindings_path.as_ref() {
        KeyboardService::load_from_file(path).unwrap_or_else(|_| KeyboardService::new())
    } else {
        KeyboardService::new()
    };

    use_context_provider(|| keyboard_service.clone());

    rsx! {
        {children}
    }
}

/// Imperative shell: Load key bindings from Nickel file with contract enforcement.
fn load_keybindings_from_file(path: &str) -> Result<KeyBindings, KeybindingsError> {
    let file_path = std::path::Path::new(path);

    // Resolve to .ncl path
    let ncl_path = if file_path.extension().and_then(|e| e.to_str()) == Some("ncl") {
        file_path.to_path_buf()
    } else {
        file_path.with_extension("ncl")
    };

    seaglass_config_nickel::evaluate_keybindings_file::<KeyBindings>(&ncl_path).map_err(|e| {
        KeybindingsError::ParseError(format!(
            "Nickel evaluation failed for {}: {e}",
            ncl_path.display()
        ))
    })
}
