use super::*;

pub(super) fn openssl_config() -> &'static str {
    r#"[req]
default_bits = 2048
prompt = no
default_md = sha256
distinguished_name = dn
req_extensions = req_ext
[dn]
CN = 127.0.0.1
[req_ext]
subjectAltName = @alt_names
[alt_names]
IP.1 = 127.0.0.1
DNS.1 = localhost
"#
}

pub(super) fn client_expression(repo_ref: &str) -> String {
    format!(
        r#"let flake = builtins.getFlake "{repo_ref}"; system = builtins.currentSystem; pkgs = import flake.inputs.nixpkgs {{ inherit system; }}; in pkgs.postgresql_17"#
    )
}

pub(super) fn flake_ref(repo: &std::path::Path) -> Result<String> {
    let path = repo
        .to_str()
        .ok_or_else(|| RailError::Message("repository path is not valid UTF-8".to_string()))?;
    Ok(format!("path:{}", escape_string(path)))
}

fn escape_string(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

pub(super) fn image_expression(repo_ref: &str) -> String {
    format!(
        r#"let
  flake = builtins.getFlake "{repo_ref}";
  system = builtins.currentSystem;
  pkgs = import flake.inputs.nixpkgs {{ inherit system; }};
in
pkgs.dockerTools.streamLayeredImage {{
  name = "{IMAGE_NAME}";
  tag = "{IMAGE_TAG}";
  contents = [ pkgs.bash pkgs.coreutils pkgs.findutils pkgs.gnugrep pkgs.postgresql_17 ];
  extraCommands = ''
    mkdir -p etc tmp var/lib/postgresql
    echo 'postgres:x:999:999:PostgreSQL:/tmp:/bin/bash' > etc/passwd
    echo 'postgres:x:999:' > etc/group
    chmod 1777 tmp
  '';
  config = {{
    User = "999:999";
    ExposedPorts = {{ "{POSTGRES_CONTAINER_PORT}/tcp" = {{}}; }};
    Env = [
      "PGDATA=/tmp/pgdata"
      "PATH=${{pkgs.postgresql_17}}/bin:${{pkgs.coreutils}}/bin:${{pkgs.findutils}}/bin:${{pkgs.gnugrep}}/bin:${{pkgs.bash}}/bin"
    ];
    Cmd = [ "${{pkgs.bash}}/bin/bash" "-lc" ''
      set -euo pipefail
      PASSWORD=$(cat /run/seaglass/postgres-password)
      install -d -m 700 "$PGDATA"
      printf '%s\n' "$PASSWORD" > /tmp/postgres-password
      initdb -D "$PGDATA" --username={POSTGRES_USER} --pwfile=/tmp/postgres-password --auth-host=scram-sha-256 --auth-local=trust >/tmp/initdb.log
      printf 'hostssl all all all scram-sha-256\n' >> "$PGDATA/pg_hba.conf"
      cp /run/seaglass/certs/server.crt "$PGDATA/server.crt"
      cp /run/seaglass/certs/server.key "$PGDATA/server.key"
      chmod 600 "$PGDATA/server.key"
      exec postgres -D "$PGDATA" \
        -c listen_addresses='*' \
        -c ssl=on \
        -c ssl_cert_file="$PGDATA/server.crt" \
        -c ssl_key_file="$PGDATA/server.key" \
        -c unix_socket_directories=/tmp
    '' ];
  }};
}}
"#
    )
}

pub(super) fn seed_sql() -> String {
    format!(
        r#"CREATE SCHEMA IF NOT EXISTS {POSTGRES_SCHEMA};
DROP TABLE IF EXISTS {POSTGRES_SCHEMA}.{POSTGRES_TABLE};
CREATE TABLE {POSTGRES_SCHEMA}.{POSTGRES_TABLE} (id integer PRIMARY KEY, label text NOT NULL);
INSERT INTO {POSTGRES_SCHEMA}.{POSTGRES_TABLE} (id, label) VALUES
  (1, 'alpha'),
  (2, 'bravo'),
  (3, 'charlie'),
  (4, 'delta'),
  (5, 'echo'),
  (6, 'foxtrot'),
  (7, 'golf');
"#
    )
}

pub(super) fn readme() -> String {
    format!(
        r#"# Postgres Nix-container live smoke

## Scope

This default-off rail builds a local Postgres 17 service from a Nix `dockerTools.streamLayeredImage` expression using the repository flake's pinned `nixpkgs` input. The service listens only on loopback, requires TLS, and exposes only the allow-listed `{POSTGRES_SCHEMA}.{POSTGRES_TABLE}` table seeded for this smoke.

## Executed rails

- `scripts/check-postgres-live-smoke.sh`
- `scripts/check-postgres-rust-adapter-smoke.sh`
- `scripts/check-postgres-live-integration-harness.sh`
- `scripts/check-postgres-production-promotion-evidence.sh --self-test`
- `scripts/check-postgres-production-promotion-evidence.sh`
- `scripts/check-connector-readiness-summary.sh --summary`

## Redaction and promotion boundary

Artifacts contain hash-only receipts and command logs. Local ephemeral credential material, private keys, certificate authority material, and seed SQL stay in a temporary directory and are removed after the run. This remains non-promoting harness evidence: Postgres stays `production_supported=false` and `eligible_for_promotion=false`.
"#
    )
}
