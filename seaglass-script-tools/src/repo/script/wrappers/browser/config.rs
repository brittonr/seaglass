use super::*;

pub(super) fn load(repo: &std::path::Path) -> Result<ServeAppConfig> {
    debug_assert!(!repo.as_os_str().is_empty());

    let config =
        std::fs::read_to_string(repo.join("seaglass-test-harness/src/configs/e2e_defaults.ncl"))?;
    let serve_endpoint_text = parse_nickel_port(NickelField {
        config: &config,
        name: "app_url",
    })
    .unwrap_or_else(|| "8090".to_string());
    let build_profile = parse_nickel_string(NickelField {
        config: &config,
        name: "build_profile",
    })
    .unwrap_or_else(|| "wasm-dev".to_string());
    let target = writable_target_dir(repo)?;
    let output_profile = if build_profile.contains("release") {
        "release"
    } else {
        "debug"
    };
    let build_dir = target.join(format!("dx/seaglass-web/{output_profile}/web/public"));
    Ok(ServeAppConfig {
        serve_endpoint_text,
        build_profile,
        target,
        build_dir,
    })
}

pub(super) fn maybe_build(
    repo: &std::path::Path,
    config: &ServeAppConfig,
    should_skip_build: bool,
) -> Result<()> {
    debug_assert!(!repo.as_os_str().is_empty());
    debug_assert!(!config.build_profile.is_empty());

    if should_skip_build {
        return Ok(());
    }
    println!("Building WASM (profile: {})...", config.build_profile);
    let mut build = std::process::Command::new("dx");
    build
        .current_dir(repo)
        .env("SEAGLASS_SAMPLE_DATA", "true")
        .env("CARGO_TARGET_DIR", &config.target)
        .args([
            "build",
            "--package",
            "seaglass-web",
            "--profile",
            &config.build_profile,
        ]);
    command_status(build)
}

pub(super) fn ensure_output(build_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!build_dir.as_os_str().is_empty());
    debug_assert!(!APP_PIDFILE.is_empty());

    if !build_dir.join("index.html").is_file() {
        return Err(Error::Message(format!(
            "ERROR: No build output at {}",
            build_dir.display()
        )));
    }
    Ok(())
}
#[derive(Clone, Copy)]
pub(crate) struct NickelField<'a> {
    pub(crate) config: &'a str,
    pub(crate) name: &'a str,
}

pub(crate) fn parse_nickel_string(field: NickelField<'_>) -> Option<String> {
    field.config.lines().find_map(|line| {
        let trimmed = line.trim();
        let remainder = trimmed.strip_prefix(field.name)?;
        let (_, value) = remainder.split_once('=')?;
        Some(
            value
                .split_once('#')
                .map_or(value, |(before_comment, _)| before_comment)
                .trim()
                .trim_matches(',')
                .trim_matches('"')
                .to_string(),
        )
    })
}

pub(crate) fn parse_nickel_port(field: NickelField<'_>) -> Option<String> {
    parse_nickel_string(field)
        .and_then(|url| url.rsplit_once(':').map(|(_, port)| port.to_string()))
}

fn writable_target_dir(repo: &std::path::Path) -> Result<std::path::PathBuf> {
    debug_assert!(!repo.as_os_str().is_empty());
    debug_assert!(std::ffi::OsStr::new("CARGO_TARGET_DIR").to_str().is_some());

    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo.join("target"));
    if std::fs::create_dir_all(&target).is_err() {
        eprintln!(
            "WARNING: CARGO_TARGET_DIR={} cannot be created; using {}/target",
            target.display(),
            repo.display()
        );
        return Ok(repo.join("target"));
    }
    let probe = target.join(format!(".serve-app-write.{}", std::process::id()));
    if std::fs::create_dir(&probe).is_err() {
        eprintln!(
            "WARNING: CARGO_TARGET_DIR={} is not writable; using {}/target",
            target.display(),
            repo.display()
        );
        return Ok(repo.join("target"));
    }
    std::fs::remove_dir(probe)?;
    Ok(target)
}
