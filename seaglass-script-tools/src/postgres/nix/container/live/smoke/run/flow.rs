use super::*;

pub(super) fn execute(config: &RailConfig) -> Result<()> {
    debug_assert!(!config.repo.as_os_str().is_empty());
    debug_assert!(!config.evidence_dir.as_os_str().is_empty());

    std::fs::create_dir_all(&config.evidence_dir)?;
    std::fs::write(config.evidence_dir.join("README.md"), assets::readme())?;

    let temp = TempDirGuard::create()?;
    let certs_dir = temp.path().join("certs");
    std::fs::create_dir(&certs_dir)?;
    setup::write_file(temp.path().join("openssl.cnf"), assets::openssl_config())?;
    setup::write_file(
        temp.path().join("postgres-image.nix"),
        assets::image_expression(&assets::flake_ref(&config.repo)?),
    )?;
    setup::write_file(temp.path().join("seed.sql"), assets::seed_sql())?;
    setup::generate_password(temp.path())?;
    setup::generate_certificates(temp.path(), &certs_dir)?;

    service::build_and_load(config, temp.path())?;
    let host_endpoint = service::allocate_loopback_port()?;
    std::fs::write(
        config.evidence_dir.join("host-port.txt"),
        format!("{host_endpoint}\n"),
    )?;
    let _container = service::start(config, temp.path(), host_endpoint)?;
    let psql_dir = service::find_client_dir(config)?;
    service::wait_until_ready(config, temp.path(), &psql_dir, host_endpoint)?;
    service::seed_database(config, temp.path(), &psql_dir, host_endpoint)?;
    env::run_scripts(config, temp.path(), &psql_dir, host_endpoint)?;
    service::capture_log(config)?;
    Ok(())
}
