//! Pure web app bootstrap planning.
//!
//! This module is the deterministic core for application startup decisions. It
//! consumes explicit facts gathered by the web shell and returns typed actions
//! for that shell to perform. Browser storage, radio setup, document loading,
//! pipeline construction, timestamps, logging, and migrations stay outside
//! this planner.

const THEME_DARK: &str = "dark";
const THEME_RETRO: &str = "retro";
const THEME_LIGHT: &str = "light";

/// Shell fact describing whether persisted pipeline state was available.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PersistedPipelineFact {
    /// The shell found a persisted document and can load it.
    Available,
    /// The shell checked storage and found no persisted document.
    Missing,
    /// The shell observed a storage/document read failure and will create an empty pipeline.
    ReadFailed,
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

/// Decide pipeline startup behavior from explicit storage facts.
pub const fn plan_pipeline_bootstrap(
    persisted_pipeline: PersistedPipelineFact,
) -> PipelineBootstrapAction {
    match persisted_pipeline {
        PersistedPipelineFact::Available => PipelineBootstrapAction::LoadPersistedDocument,
        PersistedPipelineFact::Missing | PersistedPipelineFact::ReadFailed => {
            PipelineBootstrapAction::CreateEmptyPipeline
        }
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
        pipeline_action: plan_pipeline_bootstrap(facts.persisted_pipeline),
        theme_action: plan_theme_bootstrap(facts.configured_theme, facts.saved_theme_preference),
        run_storage_migrations: plan_storage_migrations(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        plan_pipeline_bootstrap, plan_theme_bootstrap, ConfiguredTheme, PersistedPipelineFact,
        PipelineBootstrapAction, ThemeBootstrapAction, ThemePreferenceFact,
    };

    const DARK_THEME_NAME: &str = "dark";
    const RETRO_THEME_NAME: &str = "retro";
    const INVALID_THEME_NAME: &str = "solarized";

    #[test]
    fn startup_restores_persisted_pipeline() {
        assert_eq!(
            plan_pipeline_bootstrap(PersistedPipelineFact::Available),
            PipelineBootstrapAction::LoadPersistedDocument,
        );
    }

    #[test]
    fn startup_without_readable_storage_creates_empty_pipeline() {
        for fact in [
            PersistedPipelineFact::Missing,
            PersistedPipelineFact::ReadFailed,
        ] {
            assert_eq!(
                plan_pipeline_bootstrap(fact),
                PipelineBootstrapAction::CreateEmptyPipeline,
            );
        }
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
    fn configured_theme_applies_when_preference_storage_read_fails() {
        let theme_action = plan_theme_bootstrap(
            ConfiguredTheme::from_config_name(Some(DARK_THEME_NAME)),
            ThemePreferenceFact::ReadFailed,
        );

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
}
