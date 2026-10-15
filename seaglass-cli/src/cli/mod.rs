// src/bin/cli/mod.rs

pub mod app;
pub mod commands;
pub mod errors;
pub mod logging;
pub mod options;
pub mod pipeline;
pub mod results;
pub mod shell;

/// Deterministic command-core owner module.
#[cfg(test)]
pub mod command_core {
    pub(crate) use crate::cli::errors::handling::determine_exit_code;
}

#[cfg(test)]
mod owner_module_tests {
    use super::command_core;
    use crate::cli::errors::Error;

    const EXIT_CONFIG: i32 = 3;
    const EXIT_GENERAL: i32 = 1;

    #[test]
    fn command_core_maps_invalid_arguments_to_config_exit() {
        let error = Error::InvalidArguments {
            message: "bad option".to_string(),
        };

        assert_eq!(command_core::determine_exit_code(&error), EXIT_CONFIG);
    }

    #[test]
    fn command_core_maps_io_error_to_general_exit() {
        let error = Error::Io {
            source: std::io::Error::other("io"),
        };

        assert_eq!(command_core::determine_exit_code(&error), EXIT_GENERAL);
    }
}
