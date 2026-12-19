type Error = crate::cli::errors::Error;
type Outcome<T> = crate::cli::errors::Result<T>;
type Timestamp = chrono::DateTime<chrono::Utc>;

pub(super) fn required_string(matches: &clap::ArgMatches, argument: &str) -> Outcome<String> {
    matches
        .try_get_one::<String>(argument)
        .ok()
        .flatten()
        .cloned()
        .ok_or_else(|| Error::InvalidArguments {
            message: "Pipeline file path is required.".to_string(),
        })
}

pub(super) fn optional_path(
    matches: &clap::ArgMatches,
    argument: &str,
) -> Option<std::path::PathBuf> {
    matches
        .try_get_one::<String>(argument)
        .ok()
        .flatten()
        .map(std::path::PathBuf::from)
}

pub(super) fn flag(matches: &clap::ArgMatches, argument: &str) -> bool {
    matches
        .try_get_one::<bool>(argument)
        .ok()
        .flatten()
        .copied()
        .unwrap_or(false)
}

pub(crate) fn lib_paths_from_matches(
    matches: &clap::ArgMatches,
) -> Outcome<Vec<std::path::PathBuf>> {
    let mut paths: Vec<std::path::PathBuf> = matches
        .try_get_many::<String>("lib-path")
        .ok()
        .flatten()
        .map(|vals| vals.map(std::path::PathBuf::from).collect())
        .unwrap_or_default();

    for path in &paths {
        // `--lib-path ''` used to trip a debug assertion (exit 101) before this check.
        if path.as_os_str().is_empty() {
            return Err(Error::InvalidRuntimeOptions {
                reason: "--lib-path must not be empty".to_string(),
            });
        }
        if !path.is_dir() {
            return Err(Error::InvalidRuntimeOptions {
                reason: format!(
                    "--lib-path '{}' does not exist or is not a directory",
                    path.display()
                ),
            });
        }
    }

    paths.extend(resolve_env_lib_paths()?);
    debug_assert!(paths.iter().all(|path| path.is_dir()));
    Ok(paths)
}

/// Parse `SEAGLASS_LIB_PATH` entries. An empty segment (a stray `:`) is skipped, but a named
/// entry that is not a directory fails like an invalid `--lib-path`: silently dropping it made a
/// mistyped environment entry look like a module that vanished.
fn resolve_env_lib_paths() -> Outcome<Vec<std::path::PathBuf>> {
    const ENV_KEY: &str = "SEAGLASS_LIB_PATH";
    debug_assert_ne!(ENV_KEY, "");
    let mut paths = Vec::new();
    for entry in std::env::var(ENV_KEY).unwrap_or_default().split(':') {
        if entry.is_empty() {
            continue;
        }
        let path = std::path::PathBuf::from(entry);
        if !path.is_dir() {
            return Err(Error::InvalidRuntimeOptions {
                reason: format!(
                    "SEAGLASS_LIB_PATH entry '{}' does not exist or is not a directory",
                    path.display()
                ),
            });
        }
        paths.push(path);
    }
    debug_assert!(paths.iter().all(|p| p.is_dir()));
    Ok(paths)
}

pub(super) fn parse_optional_usize(
    matches: &clap::ArgMatches,
    argument: &str,
) -> std::result::Result<Option<usize>, String> {
    matches
        .try_get_one::<String>(argument)
        .ok()
        .flatten()
        .map_or(Ok(None), |raw| {
            parse_usize(ParseNumericInput { raw, argument }).map(Some)
        })
}

pub(super) fn parse_optional_u32(
    matches: &clap::ArgMatches,
    argument: &str,
) -> std::result::Result<Option<u32>, String> {
    matches
        .try_get_one::<String>(argument)
        .ok()
        .flatten()
        .map_or(Ok(None), |raw| {
            raw.parse::<u32>()
                .map(Some)
                .map_err(|error| format!("Invalid --{argument} value '{raw}': {error}"))
        })
}

struct ParseNumericInput<'a> {
    raw: &'a str,
    argument: &'a str,
}

fn parse_usize(input: ParseNumericInput<'_>) -> std::result::Result<usize, String> {
    input.raw.parse::<usize>().map_err(|error| {
        format!(
            "Invalid --{} value '{}': {error}",
            input.argument, input.raw
        )
    })
}

fn parse_execution_timestamp(
    matches: &clap::ArgMatches,
) -> std::result::Result<Option<Timestamp>, String> {
    let raw_timestamp = matches
        .try_get_one::<String>("execution-timestamp")
        .ok()
        .flatten();
    let Some(raw_timestamp) = raw_timestamp else {
        return Ok(None);
    };
    match chrono::DateTime::parse_from_rfc3339(raw_timestamp) {
        Ok(timestamp) => Ok(Some(timestamp.with_timezone(&chrono::Utc))),
        Err(error) => Err(format!(
            "Invalid --execution-timestamp value '{raw_timestamp}': {error}. Use an RFC 3339 timestamp such as 2024-01-01T00:00:00Z"
        )),
    }
}

pub(super) fn parse_execution_timestamp_if_present(
    matches: &clap::ArgMatches,
) -> std::result::Result<Option<Timestamp>, String> {
    parse_execution_timestamp(matches)
}

/// Parse the `--on-failure` override into its pipeline enum.
pub(super) fn validation_failure_mode(
    matches: &clap::ArgMatches,
) -> Outcome<Option<seaglass_types::pipeline::config::ValidationFailureMode>> {
    match matches
        .try_get_one::<String>("on-failure")
        .ok()
        .flatten()
        .map(String::as_str)
    {
        None => Ok(None),
        Some("keep") => Ok(Some(
            seaglass_types::pipeline::config::ValidationFailureMode::Keep,
        )),
        Some("split") => Ok(Some(
            seaglass_types::pipeline::config::ValidationFailureMode::Split,
        )),
        Some(other) => Err(Error::InvalidArguments {
            message: format!("--on-failure must be keep or split, got '{other}'"),
        }),
    }
}
