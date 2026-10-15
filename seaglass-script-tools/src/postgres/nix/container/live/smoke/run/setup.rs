use super::*;

pub(super) fn write_file(path: std::path::PathBuf, body: impl AsRef<[u8]>) -> Result<()> {
    std::fs::write(path, body).map_err(RailError::from)
}

pub(super) fn generate_password(temp: &std::path::Path) -> Result<()> {
    let password = temp.join("postgres-password");
    process::run_capture(
        std::process::Command::new("openssl")
            .arg("rand")
            .arg("-hex")
            .arg(PASSWORD_HEX_BYTES),
        &password,
        &temp.join("password.stderr"),
    )?;
    set_world_readable(&password)
}

fn set_world_readable(path: &std::path::Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            path,
            std::fs::Permissions::from_mode(WORLD_READABLE_FILE_MODE),
        )?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

pub(super) fn generate_certificates(
    temp: &std::path::Path,
    certs_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!temp.as_os_str().is_empty());
    debug_assert!(!certs_dir.as_os_str().is_empty());

    let paths = CertificatePaths::new(temp);
    generate_ca_certificate(&paths)?;
    generate_server_certificate(&paths)?;
    install_server_certificates(&paths, certs_dir)
}

struct CertificatePaths {
    ca_key: std::path::PathBuf,
    ca_crt: std::path::PathBuf,
    server_key: std::path::PathBuf,
    server_csr: std::path::PathBuf,
    server_crt: std::path::PathBuf,
    openssl_cnf: std::path::PathBuf,
}

impl CertificatePaths {
    fn new(temp: &std::path::Path) -> Self {
        Self {
            ca_key: temp.join("ca.key"),
            ca_crt: temp.join("ca.crt"),
            server_key: temp.join("server.key"),
            server_csr: temp.join("server.csr"),
            server_crt: temp.join("server.crt"),
            openssl_cnf: temp.join("openssl.cnf"),
        }
    }
}

fn generate_ca_certificate(paths: &CertificatePaths) -> Result<()> {
    debug_assert!(!paths.ca_key.as_os_str().is_empty());
    debug_assert!(!paths.ca_crt.as_os_str().is_empty());

    process::command_ok(
        std::process::Command::new("openssl")
            .arg("genrsa")
            .arg("-out")
            .arg(&paths.ca_key)
            .arg(KEY_BITS),
    )?;
    process::command_ok(
        std::process::Command::new("openssl")
            .arg("req")
            .arg("-x509")
            .arg("-new")
            .arg("-nodes")
            .arg("-key")
            .arg(&paths.ca_key)
            .arg("-sha256")
            .arg("-days")
            .arg(CERT_DAYS)
            .arg("-subj")
            .arg("/CN=seaglass-local-postgres-ca")
            .arg("-out")
            .arg(&paths.ca_crt),
    )
}

fn generate_server_certificate(paths: &CertificatePaths) -> Result<()> {
    debug_assert!(!paths.server_key.as_os_str().is_empty());
    debug_assert!(!paths.openssl_cnf.as_os_str().is_empty());

    process::command_ok(
        std::process::Command::new("openssl")
            .arg("genrsa")
            .arg("-out")
            .arg(&paths.server_key)
            .arg(KEY_BITS),
    )?;
    create_server_certificate_request(paths)?;
    sign_server_certificate(paths)
}

fn create_server_certificate_request(paths: &CertificatePaths) -> Result<()> {
    debug_assert!(!paths.server_key.as_os_str().is_empty());
    debug_assert!(!paths.server_csr.as_os_str().is_empty());

    process::command_ok(
        std::process::Command::new("openssl")
            .arg("req")
            .arg("-new")
            .arg("-key")
            .arg(&paths.server_key)
            .arg("-out")
            .arg(&paths.server_csr)
            .arg("-config")
            .arg(&paths.openssl_cnf),
    )
}

fn sign_server_certificate(paths: &CertificatePaths) -> Result<()> {
    debug_assert!(!paths.server_csr.as_os_str().is_empty());
    debug_assert!(!paths.ca_crt.as_os_str().is_empty());

    process::command_ok(
        std::process::Command::new("openssl")
            .arg("x509")
            .arg("-req")
            .arg("-in")
            .arg(&paths.server_csr)
            .arg("-CA")
            .arg(&paths.ca_crt)
            .arg("-CAkey")
            .arg(&paths.ca_key)
            .arg("-CAcreateserial")
            .arg("-out")
            .arg(&paths.server_crt)
            .arg("-days")
            .arg(CERT_DAYS)
            .arg("-sha256")
            .arg("-extensions")
            .arg("req_ext")
            .arg("-extfile")
            .arg(&paths.openssl_cnf),
    )
}

fn install_server_certificates(
    paths: &CertificatePaths,
    certs_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!paths.server_key.as_os_str().is_empty());
    debug_assert!(!certs_dir.as_os_str().is_empty());

    std::fs::copy(&paths.server_key, certs_dir.join("server.key"))?;
    std::fs::copy(&paths.server_crt, certs_dir.join("server.crt"))?;
    set_world_readable(&certs_dir.join("server.key"))?;
    set_world_readable(&certs_dir.join("server.crt"))
}
