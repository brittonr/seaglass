type Outcome<T> = crate::cli::errors::Result<T>;

fn wrap_host(
    host: impl seaglass_registry_model::ProviderEndpointHost + 'static,
) -> Option<seaglass_registry_model::ProviderHostCapability> {
    Some(seaglass_registry_model::ProviderHostCapability(
        std::sync::Arc::new(host),
    ))
}

fn invalid_argument(error: impl std::fmt::Display) -> crate::cli::errors::Error {
    crate::cli::errors::Error::InvalidArguments {
        message: error.to_string(),
    }
}

pub(in crate::cli::shell::runtime) fn from_matches(
    matches: &clap::ArgMatches,
) -> Outcome<Option<seaglass_registry_model::ProviderHostCapability>> {
    let root = matches
        .try_get_one::<String>("provider-root")
        .ok()
        .flatten();
    let ports: Vec<std::path::PathBuf> = matches
        .try_get_many::<String>("provider-port")
        .ok()
        .flatten()
        .map(|values| values.map(std::path::PathBuf::from).collect())
        .unwrap_or_default();
    resolve_host(root.map(String::as_str), ports.as_slice())
}

fn resolve_host(
    root: Option<&str>,
    ports: &[std::path::PathBuf],
) -> Outcome<Option<seaglass_registry_model::ProviderHostCapability>> {
    match (root, ports) {
        (Some(_), [_, ..]) => Err(invalid_argument(
            "--provider-root and --provider-port cannot be combined",
        )),
        (Some(root), []) => {
            super::CliLocalProviderHost::new(std::path::PathBuf::from(root)).map(wrap_host)
        }
        (None, [single]) => {
            seaglass_plugin_host::process_port::ProcessPortHost::from_config_file(single.as_path())
                .map(wrap_host)
                .map_err(invalid_argument)
        }
        (None, many) if !many.is_empty() => {
            seaglass_plugin_host::multi_process_port::MultiProcessPortHost::from_config_files(many)
                .map(wrap_host)
                .map_err(invalid_argument)
        }
        (None, _) => Ok(None),
    }
}
