use super::*;

pub(super) fn build_and_load(config: &RailConfig, temp: &std::path::Path) -> Result<()> {
    debug_assert!(!config.repo.as_os_str().is_empty());
    debug_assert!(!temp.as_os_str().is_empty());

    let result_link = temp.join("result");
    let expr = std::fs::read_to_string(temp.join("postgres-image.nix"))?;
    let mut nix_build = std::process::Command::new("nix");
    nix_build
        .current_dir(&config.repo)
        .arg("build")
        .arg("--impure")
        .arg("--expr")
        .arg(expr)
        .arg("--out-link")
        .arg(&result_link);
    process::run_capture(
        &mut nix_build,
        &config.evidence_dir.join("nix-build.log"),
        &config.evidence_dir.join("nix-build.stderr.log"),
    )?;
    let mut producer = std::process::Command::new(&result_link);
    let mut consumer = std::process::Command::new("docker");
    consumer.arg("load");
    process::pipe_command_to_command(
        &mut producer,
        &mut consumer,
        &config.evidence_dir.join("docker-load.log"),
        &config.evidence_dir.join("docker-load.stderr.log"),
    )
}

pub(super) fn allocate_loopback_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind((LOOPBACK_ADDR, 0))?;
    let host_endpoint = listener.local_addr()?.port();
    drop(listener);
    Ok(host_endpoint)
}

pub(super) fn start(
    config: &RailConfig,
    temp: &std::path::Path,
    host_endpoint: u16,
) -> Result<ServiceGuard> {
    debug_assert!(!config.evidence_dir.as_os_str().is_empty());
    debug_assert!(!temp.as_os_str().is_empty());

    match std::process::Command::new("docker")
        .arg("rm")
        .arg("-f")
        .arg(CONTAINER_NAME)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("docker cleanup exited with status {status}"),
        Err(error) => eprintln!("docker cleanup could not start: {error}"),
    }
    let loopback_mapping_arg = format!("{LOOPBACK_ADDR}:{host_endpoint}:{POSTGRES_CONTAINER_PORT}");
    let pass_mount = format!(
        "{}:/run/seaglass/postgres-password:ro",
        temp.join("postgres-password").display()
    );
    let certs_mount = format!("{}:/run/seaglass/certs:ro", temp.join("certs").display());
    let image = format!("{IMAGE_NAME}:{IMAGE_TAG}");
    let mut command = std::process::Command::new("docker");
    command
        .arg("run")
        .arg("-d")
        .arg("--name")
        .arg(CONTAINER_NAME)
        .arg("-p")
        .arg(loopback_mapping_arg)
        .arg("-v")
        .arg(pass_mount)
        .arg("-v")
        .arg(certs_mount)
        .arg(image);
    process::run_capture(
        &mut command,
        &config.evidence_dir.join("docker-run.log"),
        &config.evidence_dir.join("docker-run.stderr.log"),
    )?;
    Ok(ServiceGuard)
}

pub(super) fn find_client_dir(config: &RailConfig) -> Result<std::path::PathBuf> {
    debug_assert!(!config.repo.as_os_str().is_empty());
    debug_assert!(!config.evidence_dir.as_os_str().is_empty());

    let expr = assets::client_expression(&assets::flake_ref(&config.repo)?);
    let mut command = std::process::Command::new("nix");
    command
        .current_dir(&config.repo)
        .arg("build")
        .arg("--impure")
        .arg("--no-link")
        .arg("--print-out-paths")
        .arg("--expr")
        .arg(expr);
    let output = command.output()?;
    if !output.status.success() {
        std::fs::write(
            config.evidence_dir.join("postgres-client-nix.stderr.log"),
            output.stderr,
        )?;
        return Err(RailError::CommandFailed {
            program: "nix".to_string(),
            status: output.status.code().unwrap_or(FAILURE_EXIT),
        });
    }
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let path = std::path::PathBuf::from(line);
        if path.join("bin/psql").is_file() {
            return Ok(path);
        }
    }
    Err(RailError::Message(
        "nix postgresql_17 output did not include bin/psql".to_string(),
    ))
}

pub(super) fn wait_until_ready(
    config: &RailConfig,
    temp: &std::path::Path,
    psql_dir: &std::path::Path,
    host_endpoint: u16,
) -> Result<()> {
    debug_assert!(READY_ATTEMPTS > 0);
    debug_assert!(!psql_dir.as_os_str().is_empty());

    for attempt in 0..READY_ATTEMPTS {
        let status = psql_command(temp, psql_dir, host_endpoint)
            .arg("--command")
            .arg("SELECT 1")
            .stdout(std::fs::File::create(
                config.evidence_dir.join("readiness-psql.stdout"),
            )?)
            .stderr(std::fs::File::create(
                config.evidence_dir.join("readiness-psql.stderr"),
            )?)
            .status()?;
        if status.success() {
            return Ok(());
        }
        capture_log(config)?;
        let next_attempt = attempt.checked_add(1).ok_or_else(|| {
            RailError::Message("container readiness attempt overflow".to_string())
        })?;
        if next_attempt < READY_ATTEMPTS {
            std::thread::sleep(READY_SLEEP);
        }
    }
    Err(RailError::Message(
        "container did not become ready".to_string(),
    ))
}

pub(super) fn seed_database(
    config: &RailConfig,
    temp: &std::path::Path,
    psql_dir: &std::path::Path,
    host_endpoint: u16,
) -> Result<()> {
    let mut command = psql_command(temp, psql_dir, host_endpoint);
    command.arg("--file").arg(temp.join("seed.sql"));
    process::run_capture(
        &mut command,
        &config.evidence_dir.join("seed.log"),
        &config.evidence_dir.join("seed.stderr.log"),
    )
}

fn psql_command(
    temp: &std::path::Path,
    psql_dir: &std::path::Path,
    host_endpoint: u16,
) -> std::process::Command {
    let mut command = std::process::Command::new(psql_dir.join("bin/psql"));
    command
        .arg("--no-psqlrc")
        .arg("--set=ON_ERROR_STOP=1")
        .arg("--tuples-only")
        .arg("--no-align")
        .env("PGPASSWORD", env::read_password(temp).unwrap_or_default())
        .env("PGSSLMODE", "require")
        .env("PGHOST", LOOPBACK_ADDR)
        .env("PGPORT", host_endpoint.to_string())
        .env("PGDATABASE", POSTGRES_DATABASE)
        .env("PGUSER", POSTGRES_USER);
    command
}
pub(super) fn capture_log(config: &RailConfig) -> Result<()> {
    let mut command = std::process::Command::new("docker");
    command.arg("logs").arg(CONTAINER_NAME);
    process::run_capture_allow_failure(
        &mut command,
        &config.evidence_dir.join("container.log"),
        &config.evidence_dir.join("container.stderr.log"),
    )
}
