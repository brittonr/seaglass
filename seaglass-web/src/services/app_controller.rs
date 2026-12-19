//! Main application controller
//!
//! This service orchestrates the main application lifecycle, initialization,
//! and state management. It extracts core application logic from main.rs
//! to improve modularity and testability.

#![allow(dead_code)]
use crate::commands::CommandHistory;
use crate::models::DataChannel;
#[cfg(target_arch = "wasm32")]
use crate::services::app_bootstrap::{ConfiguredTheme, ThemeBootstrapAction, ThemePreferenceFact};
use crate::services::app_bootstrap::{
    DemoLaunchSetting, PersistedPipelineFact, PipelineBootstrapAction, SampleDataSetting,
};
use crate::theme::{init_theme, ThemeChannel, ThemeState};
use dioxus_radio::prelude::*;
use dioxus_sdk::storage::{LocalStorage, StorageBacking};
use seaglass_types::pipeline::Pipeline;
use serde::{de::DeserializeOwned, Serialize};

const SAMPLE_DATA_ENV_VAR: &str = "SEAGLASS_SAMPLE_DATA";
const INITIAL_NODE_NAME: &str = "Node 1";
#[cfg(target_arch = "wasm32")]
const TERMINAL_THEME_STORAGE_KEY: &str = "terminal-theme";

/// Application controller responsible for initialization and lifecycle management
pub struct AppController;

impl AppController {
    /// Imperative shell: initialize the application with logging, transformations, and migrations.
    ///
    /// Note: Panic hook is NOT set here. Dioxus-web devtools (default feature)
    /// installs its own panic hook inside `dioxus::launch()` that logs to
    /// console.error with a JS stack trace AND shows a toast notification.
    /// That hook also benefits from the console monkey-patch that forwards
    /// output to `dx serve`.
    pub fn initialize() {
        // Load user app config (Nickel merge with defaults)
        let app_config = crate::services::app_config_service::load();
        tracing::info!(
            "AppController: Loaded app config (theme: {:?})",
            app_config.theme.name
        );

        // Apply theme from config if user has an override and no localStorage preference exists.
        #[cfg(target_arch = "wasm32")]
        {
            let theme_storage = crate::services::browser_platform::BrowserLocalStorage;
            let configured_theme =
                ConfiguredTheme::from_config_name(app_config.theme.name.as_deref());
            let saved_theme_preference =
                Self::read_theme_preference_fact(configured_theme, &theme_storage);
            let theme_action = crate::services::app_bootstrap::plan_theme_bootstrap(
                configured_theme,
                saved_theme_preference,
            );
            Self::apply_theme_bootstrap_action(
                &theme_storage,
                app_config.theme.name.as_deref(),
                theme_action,
            );
        }

        // Run storage migrations.
        if crate::services::app_bootstrap::plan_storage_migrations() {
            crate::services::migration_service::run_storage_migrations();
        }
    }

    /// Imperative shell: initialize radio stations with persistent data.
    pub fn initialize_radio_stations() {
        // Initialize pipeline radio station
        use_init_radio_station::<Pipeline, DataChannel>(|| Self::load_pipeline_state());

        // Initialize theme radio station
        use_init_radio_station::<ThemeState, ThemeChannel>(
            || match crate::services::storage::get::<ThemeState>("theme_state") {
                Some(state) => state,
                None => {
                    let (state, warnings) = init_theme();
                    for warning in &warnings {
                        tracing::warn!("{warning}");
                    }
                    state
                }
            },
        );

        // Initialize command history for the new command pattern system
        use_init_radio_station::<CommandHistory, DataChannel>(|| CommandHistory::new());
    }

    /// Imperative shell: load pipeline state based on environment configuration.
    fn load_pipeline_state() -> Pipeline {
        let sample_data_setting =
            SampleDataSetting::from_env_value(std::env::var(SAMPLE_DATA_ENV_VAR).ok().as_deref());
        let demo_launch_setting = Self::demo_launch_setting();

        if matches!(sample_data_setting, SampleDataSetting::Fresh)
            || matches!(demo_launch_setting, DemoLaunchSetting::TrueE2eDemo)
        {
            let action = crate::services::app_bootstrap::plan_pipeline_bootstrap_with_demo(
                demo_launch_setting,
                sample_data_setting,
                PersistedPipelineFact::NotChecked,
            );
            return Self::pipeline_from_bootstrap_action(action, None);
        }

        let persisted_pipeline = crate::services::document_persistence::load_pipeline_document();
        let persisted_pipeline_fact =
            PersistedPipelineFact::from_availability(persisted_pipeline.is_some());
        let action = crate::services::app_bootstrap::plan_pipeline_bootstrap_with_demo(
            demo_launch_setting,
            sample_data_setting,
            persisted_pipeline_fact,
        );

        Self::pipeline_from_bootstrap_action(action, persisted_pipeline)
    }

    /// Imperative shell: apply a pure pipeline bootstrap action.
    fn pipeline_from_bootstrap_action(
        action: PipelineBootstrapAction,
        persisted_pipeline: Option<Pipeline>,
    ) -> Pipeline {
        match action {
            PipelineBootstrapAction::LoadPersistedDocument => match persisted_pipeline {
                Some(pipeline) => pipeline,
                None => {
                    tracing::warn!(
                        "Bootstrap planner requested persisted pipeline, but none was loaded"
                    );
                    Self::create_empty_pipeline()
                }
            },
            PipelineBootstrapAction::UseSampleData => seaglass_runtime::export::with_sample_data(),
            PipelineBootstrapAction::UseTrueE2eDemo => {
                seaglass_runtime::export::with_true_e2e_demo_data()
            }
            PipelineBootstrapAction::CreateEmptyPipeline => Self::create_empty_pipeline(),
        }
    }

    fn demo_launch_setting() -> DemoLaunchSetting {
        DemoLaunchSetting::from_query(Self::browser_query_string().as_deref())
    }

    #[cfg(target_arch = "wasm32")]
    fn browser_query_string() -> Option<String> {
        web_sys::window()?.location().search().ok()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn browser_query_string() -> Option<String> {
        None
    }

    /// Imperative shell: create an empty pipeline with a shell-owned timestamp.
    fn create_empty_pipeline() -> Pipeline {
        let mut pipeline = Pipeline::create_pipeline(crate::time::rfc3339_timestamp());
        pipeline.add_node(Some(INITIAL_NODE_NAME.to_string()), None)
            .expect("first generated node has a nonempty ID and original source");
        pipeline
    }

    /// Imperative shell: loads previously saved state from LocalStorage under the given key.
    #[cfg(not(target_arch = "wasm32"))]
    fn load_persistent_state<
        T: 'static + Serialize + DeserializeOwned + Default + Clone + Send + Sync,
    >(
        key: &str,
        init_fn: impl FnOnce() -> T,
    ) -> T {
        crate::services::storage::get::<T>(key).unwrap_or_else(init_fn)
    }

    /// Imperative shell: loads previously saved state from LocalStorage under the given key (WASM version).
    #[cfg(target_arch = "wasm32")]
    fn load_persistent_state<T: 'static + Serialize + DeserializeOwned + Default + Clone>(
        key: &str,
        init_fn: impl FnOnce() -> T,
    ) -> T {
        crate::services::storage::get::<T>(key).unwrap_or_else(init_fn)
    }

    /// Imperative shell: save theme preference to localStorage.
    pub fn save_theme_preference(theme_radio: &Radio<ThemeState, ThemeChannel>) {
        LocalStorage::set("theme_state".to_string(), &*theme_radio.read());
    }

    /// Imperative shell: classify terminal theme preference storage state.
    #[cfg(target_arch = "wasm32")]
    fn read_theme_preference_fact(
        configured_theme: ConfiguredTheme,
        theme_storage: &crate::services::browser_platform::BrowserLocalStorage,
    ) -> ThemePreferenceFact {
        if !configured_theme.should_check_saved_preference() {
            return ThemePreferenceFact::NotChecked;
        }

        match crate::services::browser_platform::JsonKeyValueStorage::get_json(
            theme_storage,
            TERMINAL_THEME_STORAGE_KEY,
        ) {
            Ok(saved_theme) => ThemePreferenceFact::from_availability(saved_theme.is_some()),
            Err(error) => {
                tracing::warn!("Failed to read terminal theme preference: {error}");
                ThemePreferenceFact::ReadFailed
            }
        }
    }

    /// Imperative shell: apply a pure terminal theme bootstrap action.
    #[cfg(target_arch = "wasm32")]
    fn apply_theme_bootstrap_action(
        theme_storage: &crate::services::browser_platform::BrowserLocalStorage,
        theme_name: Option<&str>,
        action: ThemeBootstrapAction,
    ) {
        let ThemeBootstrapAction::PersistConfiguredTheme { storage_value } = action else {
            return;
        };

        match crate::services::browser_platform::JsonKeyValueStorage::set_json(
            theme_storage,
            TERMINAL_THEME_STORAGE_KEY,
            storage_value,
        ) {
            Ok(()) => {
                let applied_theme_name = theme_name.unwrap_or(storage_value);
                tracing::debug!("Applied theme from app config: {applied_theme_name}");
            }
            Err(error) => {
                tracing::warn!("Failed to persist terminal theme from app config: {error}");
            }
        }
    }
}
