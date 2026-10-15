use super::*;

const NO_ARGS: &[&str] = &[];
type Pair = (std::ffi::OsString, std::ffi::OsString);

#[derive(Clone, Copy)]
struct PairInput<'a> {
    key: &'a str,
    value: &'a str,
}

#[derive(Clone, Copy)]
struct ScriptSpec<'a> {
    script: &'a str,
    args: &'a [&'a str],
    stdout_name: &'a str,
    stderr_name: &'a str,
}

pub(super) fn run_scripts(
    config: &RailConfig,
    temp: &std::path::Path,
    psql_dir: &std::path::Path,
    host_endpoint: u16,
) -> Result<()> {
    debug_assert!(!config.repo.as_os_str().is_empty());
    debug_assert!(!psql_dir.as_os_str().is_empty());

    let envs = collect_pairs(config, temp, psql_dir, host_endpoint)?;
    let specs = [
        ScriptSpec {
            script: "scripts/check-postgres-live-smoke.sh",
            args: NO_ARGS,
            stdout_name: "psql-stdout.json",
            stderr_name: "psql-stderr.log",
        },
        ScriptSpec {
            script: "scripts/check-postgres-rust-adapter-smoke.sh",
            args: NO_ARGS,
            stdout_name: "rust-adapter-stdout.json",
            stderr_name: "rust-adapter-stderr.log",
        },
        ScriptSpec {
            script: "scripts/check-postgres-live-integration-harness.sh",
            args: NO_ARGS,
            stdout_name: "harness.log",
            stderr_name: "harness.stderr.log",
        },
        ScriptSpec {
            script: "scripts/check-postgres-production-promotion-evidence.sh",
            args: NO_ARGS,
            stdout_name: "production-checker.log",
            stderr_name: "production-checker.stderr.log",
        },
        ScriptSpec {
            script: "scripts/check-postgres-production-promotion-evidence.sh",
            args: &["--self-test"],
            stdout_name: "production-checker-self-test.log",
            stderr_name: "production-checker-self-test.stderr.log",
        },
        ScriptSpec {
            script: "scripts/check-connector-readiness-summary.sh",
            args: &["--summary"],
            stdout_name: "readiness-summary.log",
            stderr_name: "readiness-summary.stderr.log",
        },
    ];
    for spec in specs {
        run_script(config, &envs, spec)?;
    }
    Ok(())
}

fn collect_pairs(
    config: &RailConfig,
    temp: &std::path::Path,
    psql_dir: &std::path::Path,
    host_endpoint: u16,
) -> Result<Vec<Pair>> {
    debug_assert!(!config.cargo_target_dir.as_os_str().is_empty());
    debug_assert!(!psql_dir.as_os_str().is_empty());

    let password = read_password(temp)?;
    let path = path_with_client(psql_dir);
    Ok([
        cargo_pairs(config, path),
        database_pairs(temp, host_endpoint, &password),
        connector_pairs(config),
    ]
    .concat())
}

fn path_with_client(psql_dir: &std::path::Path) -> std::ffi::OsString {
    debug_assert!(!psql_dir.as_os_str().is_empty());
    debug_assert!(!LOOPBACK_ADDR.is_empty());

    let mut path = std::ffi::OsString::from(psql_dir.join("bin"));
    path.push(std::ffi::OsStr::new(":"));
    path.push(std::env::var_os("PATH").unwrap_or_default());
    path
}

fn cargo_pairs(config: &RailConfig, path: std::ffi::OsString) -> Vec<Pair> {
    debug_assert!(!config.cargo_target_dir.as_os_str().is_empty());
    debug_assert!(!path.is_empty());

    vec![
        (std::ffi::OsString::from("PATH"), path),
        pair(PairInput {
            key: "RUSTC_WRAPPER",
            value: "",
        }),
        pair(PairInput {
            key: "CARGO_BUILD_RUSTC_WRAPPER",
            value: "",
        }),
        pair(PairInput {
            key: "RUSTC_BOOTSTRAP",
            value: "1",
        }),
        (
            std::ffi::OsString::from("CARGO_TARGET_DIR"),
            config.cargo_target_dir.as_os_str().to_os_string(),
        ),
    ]
}

fn database_pairs(temp: &std::path::Path, host_endpoint: u16, password: &str) -> Vec<Pair> {
    debug_assert!(!temp.as_os_str().is_empty());
    debug_assert!(!password.is_empty());

    vec![
        pair(PairInput {
            key: "PGHOST",
            value: LOOPBACK_ADDR,
        }),
        (
            std::ffi::OsString::from("PGPORT"),
            std::ffi::OsString::from(host_endpoint.to_string()),
        ),
        pair(PairInput {
            key: "PGDATABASE",
            value: POSTGRES_DATABASE,
        }),
        pair(PairInput {
            key: "PGUSER",
            value: POSTGRES_USER,
        }),
        pair(PairInput {
            key: "PGPASSWORD",
            value: password,
        }),
        pair(PairInput {
            key: "PGSSLMODE",
            value: "require",
        }),
        (
            std::ffi::OsString::from("SSL_CERT_FILE"),
            temp.join("ca.crt").as_os_str().to_os_string(),
        ),
        (
            std::ffi::OsString::from("PGSSLROOTCERT"),
            temp.join("ca.crt").as_os_str().to_os_string(),
        ),
    ]
}

fn connector_pairs(config: &RailConfig) -> Vec<Pair> {
    debug_assert!(!config.evidence_dir.as_os_str().is_empty());
    debug_assert!(!POSTGRES_CREDENTIAL_REF_ENV.is_empty());

    vec![
        pair(PairInput {
            key: POSTGRES_CREDENTIAL_REF_ENV,
            value: POSTGRES_CREDENTIAL_REF,
        }),
        pair(PairInput {
            key: POSTGRES_SCHEMA_ENV,
            value: POSTGRES_SCHEMA,
        }),
        pair(PairInput {
            key: POSTGRES_TABLE_ENV,
            value: POSTGRES_TABLE,
        }),
        pair(PairInput {
            key: PSQL_LIVE_ENV,
            value: "1",
        }),
        pair(PairInput {
            key: RUST_ADAPTER_LIVE_ENV,
            value: "1",
        }),
        (
            std::ffi::OsString::from(PSQL_RECEIPT_ENV),
            config
                .evidence_dir
                .join("psql-receipt.json")
                .as_os_str()
                .to_os_string(),
        ),
        (
            std::ffi::OsString::from(RUST_ADAPTER_RECEIPT_ENV),
            config
                .evidence_dir
                .join("rust-adapter-receipt.json")
                .as_os_str()
                .to_os_string(),
        ),
    ]
}

fn pair(input: PairInput<'_>) -> Pair {
    debug_assert!(!input.key.is_empty());
    debug_assert!(input.value.is_char_boundary(input.value.len()));

    (
        std::ffi::OsString::from(input.key),
        std::ffi::OsString::from(input.value),
    )
}

pub(super) fn read_password(temp: &std::path::Path) -> Result<String> {
    let mut value = std::fs::read_to_string(temp.join("postgres-password"))?;
    while value.ends_with('\n') || value.ends_with('\r') {
        value.pop();
    }
    Ok(value)
}

fn run_script(config: &RailConfig, envs: &[Pair], spec: ScriptSpec<'_>) -> Result<()> {
    let mut command = std::process::Command::new(config.repo.join(spec.script));
    command
        .current_dir(&config.repo)
        .args(spec.args)
        .envs(envs.iter().cloned());
    process::run_capture(
        &mut command,
        &config.evidence_dir.join(spec.stdout_name),
        &config.evidence_dir.join(spec.stderr_name),
    )
}
