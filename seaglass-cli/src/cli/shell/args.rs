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

pub(super) fn lib_paths_from_matches(
    matches: &clap::ArgMatches,
) -> Outcome<Vec<std::path::PathBuf>> {
    let mut paths: Vec<std::path::PathBuf> = matches
        .try_get_many::<String>("lib-path")
        .ok()
        .flatten()
        .map(|vals| vals.map(std::path::PathBuf::from).collect())
        .unwrap_or_default();
    debug_assert!(paths.iter().all(|path| !path.as_os_str().is_empty()));

    for path in &paths {
        if !path.is_dir() {
            return Err(Error::PipelineConfig {
                reason: format!(
                    "--lib-path '{}' does not exist or is not a directory",
                    path.display()
                ),
            });
        }
    }

    paths.extend(resolve_env_lib_paths());
    debug_assert!(paths.iter().all(|path| path.is_dir()));
    Ok(paths)
}

fn resolve_env_lib_paths() -> Vec<std::path::PathBuf> {
    std::env::var("SEAGLASS_LIB_PATH")
        .unwrap_or_default()
        .split(':')
        .filter(|path| !path.is_empty())
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_dir())
        .collect()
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
                .map_err(|error| format!("Invalid {argument} value '{raw}': {error}. Ignoring."))
        })
}

struct ParseNumericInput<'a> {
    raw: &'a str,
    argument: &'a str,
}

fn parse_usize(input: ParseNumericInput<'_>) -> std::result::Result<usize, String> {
    input.raw.parse::<usize>().map_err(|error| {
        format!(
            "Invalid {} value '{}': {error}. Ignoring.",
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
            "Invalid execution-timestamp value '{raw_timestamp}': {error}. Falling back to shell-captured time."
        )),
    }
}

pub(super) fn parse_execution_timestamp_if_present(
    matches: &clap::ArgMatches,
) -> std::result::Result<Option<Timestamp>, String> {
    parse_execution_timestamp(matches)
}
