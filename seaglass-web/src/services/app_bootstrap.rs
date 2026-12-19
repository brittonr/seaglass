//! Pure web app bootstrap planning.
//!
//! This module is the deterministic core for application startup decisions. It
//! consumes explicit facts gathered by the web shell and returns typed actions
//! for that shell to perform. Browser storage, radio setup, document loading,
//! sample-data construction, timestamps, logging, and migrations stay outside
//! this planner.

const SAMPLE_DATA_DISABLED_FALSE: &str = "false";
const SAMPLE_DATA_DISABLED_ZERO: &str = "0";
const SAMPLE_DATA_DISABLED_NO: &str = "no";
const SAMPLE_DATA_FRESH_FRESH: &str = "fresh";
const SAMPLE_DATA_FRESH_RESET: &str = "reset";
const SAMPLE_DATA_FRESH_NEW: &str = "new";
const TRUE_E2E_DEMO_QUERY_KEY: &str = "seaglass_demo";
const TRUE_E2E_DEMO_COMPAT_QUERY_KEY: &str = "demo";
const TRUE_E2E_DEMO_QUERY_VALUE: &str = "true";
const THEME_DARK: &str = "dark";
const THEME_RETRO: &str = "retro";
const THEME_LIGHT: &str = "light";

/// Shell-supplied sample-data policy after compatibility normalization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SampleDataSetting {
    /// Sample data is disabled; persisted pipeline wins, otherwise create an empty pipeline.
    Disabled,
    /// Fresh sample data is requested; persisted pipeline state is intentionally ignored.
    Fresh,
    /// Existing compatibility default; persisted pipeline wins, otherwise sample data is loaded.
    Default,
}

/// Explicit local demo launch request gathered by the shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DemoLaunchSetting {
    /// No product demo launch has been requested.
    None,
    /// Load the canonical local true E2E demo fixture.
    TrueE2eDemo,
}

impl DemoLaunchSetting {
    /// Normalize a URL query string without reading browser globals.
    pub fn from_query(search: Option<&str>) -> Self {
        let Some(search) = search else {
            return Self::None;
        };
        let query = search.trim_start_matches('?');
        for pair in query.split('&') {
            let mut parts = pair.split('=');
            let Some(key) = parts.next() else {
                continue;
            };
            let value = parts.next().unwrap_or_default();
            if is_true_e2e_demo_query_pair(key, value) {
                return Self::TrueE2eDemo;
            }
        }
        Self::None
    }
}

fn is_true_e2e_demo_query_pair(key: &str, value: &str) -> bool {
    matches!(
        (key, value),
        (TRUE_E2E_DEMO_QUERY_KEY, TRUE_E2E_DEMO_QUERY_VALUE)
            | (TRUE_E2E_DEMO_COMPAT_QUERY_KEY, TRUE_E2E_DEMO_QUERY_VALUE)
    )
}

impl SampleDataSetting {
    /// Normalize the shell-supplied environment value without reading ambient state.
    pub fn from_env_value(value: Option<&str>) -> Self {
        match value {
            Some(SAMPLE_DATA_DISABLED_FALSE)
            | Some(SAMPLE_DATA_DISABLED_ZERO)
            | Some(SAMPLE_DATA_DISABLED_NO) => Self::Disabled,
            Some(SAMPLE_DATA_FRESH_FRESH)
            | Some(SAMPLE_DATA_FRESH_RESET)
            | Some(SAMPLE_DATA_FRESH_NEW) => Self::Fresh,
            _ => Self::Default,
        }
    }
}

/// Shell fact describing whether persisted pipeline state was available.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PersistedPipelineFact {
    /// The shell found a persisted document and can load it.
    Available,
    /// The shell checked storage and found no persisted document.
    Missing,
    /// The shell observed a storage/document read failure and will use compatibility fallback.
    ReadFailed,
    /// The shell intentionally skipped checking storage because the policy ignores it.
    NotChecked,
}

impl PersistedPipelineFact {
    /// Convert a loaded document presence flag into an explicit planner fact.
    pub const fn from_availability(is_available: bool) -> Self {
        if is_available {
            Self::Available
        } else {
            Self::Missing
        }
    }
}

/// Shell-normalized configured terminal theme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfiguredTheme {
    /// No configured theme override exists.
    None,
    /// Persist the dark terminal theme.
    Dark,
    /// Persist the retro terminal theme.
    Retro,
    /// Persist the light terminal theme.
    Light,
    /// Unknown configured theme names keep the existing compatibility fallback.
    InvalidFallbackToLight,
}

impl ConfiguredTheme {
    /// Normalize the configured theme name without reading config storage.
    pub fn from_config_name(name: Option<&str>) -> Self {
        match name.map(str::to_lowercase).as_deref() {
            None => Self::None,
            Some(THEME_DARK) => Self::Dark,
            Some(THEME_RETRO) => Self::Retro,
            Some(THEME_LIGHT) => Self::Light,
            Some(_) => Self::InvalidFallbackToLight,
        }
    }

    /// Storage value for configured themes, including the legacy invalid-name fallback.
    pub const fn storage_value(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Dark => Some(THEME_DARK),
            Self::Retro => Some(THEME_RETRO),
            Self::Light | Self::InvalidFallbackToLight => Some(THEME_LIGHT),
        }
    }

    /// Whether the shell should spend effort checking saved user preference storage.
    pub const fn should_check_saved_preference(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Shell fact describing saved terminal theme preference availability.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemePreferenceFact {
    /// A user preference exists and must not be overwritten by config.
    Available,
    /// Storage was checked and no user preference exists.
    Missing,
    /// Storage read failed; compatibility treats this like missing and logs in the shell.
    ReadFailed,
    /// Storage was not checked because no configured theme action can use it.
    NotChecked,
}

impl ThemePreferenceFact {
    /// Convert a storage presence flag into an explicit planner fact.
    pub const fn from_availability(is_available: bool) -> Self {
        if is_available {
            Self::Available
        } else {
            Self::Missing
        }
    }
}

/// Pipeline startup action for the web shell to apply.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PipelineBootstrapAction {
    /// Use the persisted pipeline already loaded by the shell.
    LoadPersistedDocument,
    /// Construct sample data in the shell.
    UseSampleData,
    /// Construct the canonical local true E2E demo in the shell.
    UseTrueE2eDemo,
    /// Construct a new empty pipeline in the shell with an explicit timestamp.
    CreateEmptyPipeline,
}

/// Theme startup action for the web shell to apply.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeBootstrapAction {
    /// Preserve the user preference already saved in storage.
    KeepSavedPreference,
    /// Persist a configured theme because no user preference blocks it.
    PersistConfiguredTheme { storage_value: &'static str },
    /// Leave the default theme path untouched.
    UseThemeDefault,
}

/// Explicit facts gathered by the web shell before planning startup behavior.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppBootstrapFacts {
    pub sample_data_setting: SampleDataSetting,
    pub persisted_pipeline: PersistedPipelineFact,
    pub configured_theme: ConfiguredTheme,
    pub saved_theme_preference: ThemePreferenceFact,
}

/// Deterministic startup plan for the shell to execute.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppBootstrapPlan {
    pub pipeline_action: PipelineBootstrapAction,
    pub theme_action: ThemeBootstrapAction,
    pub run_storage_migrations: bool,
}

/// Decide pipeline startup behavior from explicit facts.
pub const fn plan_pipeline_bootstrap(
    sample_data_setting: SampleDataSetting,
    persisted_pipeline: PersistedPipelineFact,
) -> PipelineBootstrapAction {
    plan_pipeline_bootstrap_with_demo(
        DemoLaunchSetting::None,
        sample_data_setting,
        persisted_pipeline,
    )
}

/// Decide pipeline startup behavior when a product demo launch may override storage.
pub const fn plan_pipeline_bootstrap_with_demo(
    demo_launch: DemoLaunchSetting,
    sample_data_setting: SampleDataSetting,
    persisted_pipeline: PersistedPipelineFact,
) -> PipelineBootstrapAction {
    match demo_launch {
        DemoLaunchSetting::TrueE2eDemo => PipelineBootstrapAction::UseTrueE2eDemo,
        DemoLaunchSetting::None => match sample_data_setting {
            SampleDataSetting::Fresh => PipelineBootstrapAction::UseSampleData,
            SampleDataSetting::Disabled => match persisted_pipeline {
                PersistedPipelineFact::Available => PipelineBootstrapAction::LoadPersistedDocument,
                PersistedPipelineFact::Missing
                | PersistedPipelineFact::ReadFailed
                | PersistedPipelineFact::NotChecked => PipelineBootstrapAction::CreateEmptyPipeline,
            },
            SampleDataSetting::Default => match persisted_pipeline {
                PersistedPipelineFact::Available => PipelineBootstrapAction::LoadPersistedDocument,
                PersistedPipelineFact::Missing
                | PersistedPipelineFact::ReadFailed
                | PersistedPipelineFact::NotChecked => PipelineBootstrapAction::UseSampleData,
            },
        },
    }
}

/// Decide theme preference behavior from explicit facts.
pub const fn plan_theme_bootstrap(
    configured_theme: ConfiguredTheme,
    saved_theme_preference: ThemePreferenceFact,
) -> ThemeBootstrapAction {
    let Some(storage_value) = configured_theme.storage_value() else {
        return ThemeBootstrapAction::UseThemeDefault;
    };

    match saved_theme_preference {
        ThemePreferenceFact::Available => ThemeBootstrapAction::KeepSavedPreference,
        ThemePreferenceFact::Missing
        | ThemePreferenceFact::ReadFailed
        | ThemePreferenceFact::NotChecked => {
            ThemeBootstrapAction::PersistConfiguredTheme { storage_value }
        }
    }
}

/// Decide whether the shell should run storage migrations during startup.
pub const fn plan_storage_migrations() -> bool {
    true
}

/// Build the complete deterministic bootstrap plan.
pub const fn plan_app_bootstrap(facts: AppBootstrapFacts) -> AppBootstrapPlan {
    AppBootstrapPlan {
        pipeline_action: plan_pipeline_bootstrap(
            facts.sample_data_setting,
            facts.persisted_pipeline,
        ),
        theme_action: plan_theme_bootstrap(facts.configured_theme, facts.saved_theme_preference),
        run_storage_migrations: plan_storage_migrations(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        plan_app_bootstrap, plan_pipeline_bootstrap, plan_pipeline_bootstrap_with_demo,
        plan_theme_bootstrap, AppBootstrapFacts, ConfiguredTheme, DemoLaunchSetting,
        PersistedPipelineFact, PipelineBootstrapAction, SampleDataSetting, ThemeBootstrapAction,
        ThemePreferenceFact,
    };

    const UNKNOWN_SAMPLE_DATA_SETTING: &str = "maybe";
    const UPPERCASE_DISABLED_SETTING: &str = "FALSE";
    const RESET_SAMPLE_DATA_SETTING: &str = "reset";
    const NEW_SAMPLE_DATA_SETTING: &str = "new";
    const DISABLED_SAMPLE_DATA_SETTING: &str = "false";
    const TRUE_E2E_DEMO_QUERY: &str = "?seaglass_demo=true";
    const TRUE_E2E_DEMO_COMPAT_QUERY: &str = "?demo=true";
    const FALSE_DEMO_QUERY: &str = "?seaglass_demo=false";
    const DARK_THEME_NAME: &str = "dark";
    const RETRO_THEME_NAME: &str = "retro";
    const INVALID_THEME_NAME: &str = "solarized";

    #[test]
    fn app_bootstrap_default_startup_prefers_persisted_pipeline() {
        let action = plan_pipeline_bootstrap(
            SampleDataSetting::from_env_value(None),
            PersistedPipelineFact::Available,
        );

        assert_eq!(action, PipelineBootstrapAction::LoadPersistedDocument);
    }

    #[test]
    fn app_bootstrap_default_startup_uses_sample_data_without_persisted_pipeline() {
        let action = plan_pipeline_bootstrap(
            SampleDataSetting::from_env_value(None),
            PersistedPipelineFact::Missing,
        );

        assert_eq!(action, PipelineBootstrapAction::UseSampleData);
    }

    #[test]
    fn app_bootstrap_disabled_sample_data_creates_empty_pipeline_when_missing() {
        let action = plan_pipeline_bootstrap(
            SampleDataSetting::from_env_value(Some(DISABLED_SAMPLE_DATA_SETTING)),
            PersistedPipelineFact::Missing,
        );

        assert_eq!(action, PipelineBootstrapAction::CreateEmptyPipeline);
    }

    #[test]
    fn app_bootstrap_fresh_reset_and_new_select_sample_data() {
        let reset_action = plan_pipeline_bootstrap(
            SampleDataSetting::from_env_value(Some(RESET_SAMPLE_DATA_SETTING)),
            PersistedPipelineFact::Available,
        );
        let new_action = plan_pipeline_bootstrap(
            SampleDataSetting::from_env_value(Some(NEW_SAMPLE_DATA_SETTING)),
            PersistedPipelineFact::Available,
        );

        assert_eq!(reset_action, PipelineBootstrapAction::UseSampleData);
        assert_eq!(new_action, PipelineBootstrapAction::UseSampleData);
    }

    #[test]
    fn demo_launch_query_overrides_persisted_pipeline() {
        let action = plan_pipeline_bootstrap_with_demo(
            DemoLaunchSetting::from_query(Some(TRUE_E2E_DEMO_QUERY)),
            SampleDataSetting::from_env_value(None),
            PersistedPipelineFact::Available,
        );

        assert_eq!(action, PipelineBootstrapAction::UseTrueE2eDemo);
    }

    #[test]
    fn demo_launch_compat_query_is_supported() {
        assert_eq!(
            DemoLaunchSetting::from_query(Some(TRUE_E2E_DEMO_COMPAT_QUERY)),
            DemoLaunchSetting::TrueE2eDemo
        );
    }

    #[test]
    fn demo_launch_false_query_does_not_override_storage() {
        let action = plan_pipeline_bootstrap_with_demo(
            DemoLaunchSetting::from_query(Some(FALSE_DEMO_QUERY)),
            SampleDataSetting::from_env_value(None),
            PersistedPipelineFact::Available,
        );

        assert_eq!(action, PipelineBootstrapAction::LoadPersistedDocument);
    }

    #[test]
    fn app_bootstrap_config_theme_persists_when_no_saved_preference_exists() {
        let action = plan_theme_bootstrap(
            ConfiguredTheme::from_config_name(Some(DARK_THEME_NAME)),
            ThemePreferenceFact::Missing,
        );

        assert_eq!(
            action,
            ThemeBootstrapAction::PersistConfiguredTheme {
                storage_value: DARK_THEME_NAME,
            }
        );
    }

    #[test]
    fn app_bootstrap_config_theme_preserves_existing_preference() {
        let action = plan_theme_bootstrap(
            ConfiguredTheme::from_config_name(Some(RETRO_THEME_NAME)),
            ThemePreferenceFact::Available,
        );

        assert_eq!(action, ThemeBootstrapAction::KeepSavedPreference);
    }

    #[test]
    fn app_bootstrap_unknown_sample_data_setting_falls_back_to_default_policy() {
        let unknown_action = plan_pipeline_bootstrap(
            SampleDataSetting::from_env_value(Some(UNKNOWN_SAMPLE_DATA_SETTING)),
            PersistedPipelineFact::Missing,
        );
        let uppercase_action = plan_pipeline_bootstrap(
            SampleDataSetting::from_env_value(Some(UPPERCASE_DISABLED_SETTING)),
            PersistedPipelineFact::Missing,
        );

        assert_eq!(unknown_action, PipelineBootstrapAction::UseSampleData);
        assert_eq!(uppercase_action, PipelineBootstrapAction::UseSampleData);
    }

    #[test]
    fn app_bootstrap_storage_read_failures_use_compatibility_fallbacks() {
        let pipeline_action = plan_pipeline_bootstrap(
            SampleDataSetting::Default,
            PersistedPipelineFact::ReadFailed,
        );
        let theme_action = plan_theme_bootstrap(
            ConfiguredTheme::from_config_name(Some(DARK_THEME_NAME)),
            ThemePreferenceFact::ReadFailed,
        );

        assert_eq!(pipeline_action, PipelineBootstrapAction::UseSampleData);
        assert_eq!(
            theme_action,
            ThemeBootstrapAction::PersistConfiguredTheme {
                storage_value: DARK_THEME_NAME,
            }
        );
    }

    #[test]
    fn app_bootstrap_invalid_theme_names_fall_back_to_light() {
        let action = plan_theme_bootstrap(
            ConfiguredTheme::from_config_name(Some(INVALID_THEME_NAME)),
            ThemePreferenceFact::Missing,
        );

        assert_eq!(
            action,
            ThemeBootstrapAction::PersistConfiguredTheme {
                storage_value: "light",
            }
        );
    }

    #[test]
    fn app_bootstrap_missing_persisted_fact_keeps_disabled_empty_pipeline_policy() {
        let action = plan_pipeline_bootstrap(
            SampleDataSetting::Disabled,
            PersistedPipelineFact::ReadFailed,
        );

        assert_eq!(action, PipelineBootstrapAction::CreateEmptyPipeline);
    }

    #[test]
    fn app_bootstrap_complete_plan_includes_migration_intent() {
        let facts = AppBootstrapFacts {
            sample_data_setting: SampleDataSetting::Default,
            persisted_pipeline: PersistedPipelineFact::Missing,
            configured_theme: ConfiguredTheme::None,
            saved_theme_preference: ThemePreferenceFact::NotChecked,
        };

        let plan = plan_app_bootstrap(facts);

        assert_eq!(plan.pipeline_action, PipelineBootstrapAction::UseSampleData);
        assert_eq!(plan.theme_action, ThemeBootstrapAction::UseThemeDefault);
        assert!(plan.run_storage_migrations);
    }
}
