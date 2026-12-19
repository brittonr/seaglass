let LiveExternalGate = {
  connector | String,
  opt_in_env | String,
  absent_credentials_status | String,
  benchmark_profiles | Array String,
  benchmark_opt_in_envs | Array String,
  redacted_evidence | Array String,
} in
let LiveExternalIntegrationGates = {
  gates | Array LiveExternalGate,
  required_evidence_fields | Array String,
  forbidden_evidence_fields | Array String,
} in
{
  gates = [
    {
      connector = "postgres-database",
      opt_in_env = "SEAGLASS_POSTGRES_LIVE_SMOKE=1",
      absent_credentials_status = "unsupported_or_skipped_without_support_claim",
      benchmark_profiles = ["tpch-bounded"],
      benchmark_opt_in_envs = ["SEAGLASS_POSTGRES_TPCH_LIVE=1"],
      redacted_evidence = ["endpoint_hash", "database_hash", "user_hash", "credential_ref_hash"],
    },
    {
      connector = "postgres-rust-adapter",
      opt_in_env = "SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1",
      absent_credentials_status = "unsupported_or_skipped_without_support_claim",
      benchmark_profiles = [],
      benchmark_opt_in_envs = [],
      redacted_evidence = ["endpoint_hash", "database_hash", "user_hash", "credential_ref_hash"],
    },
    {
      connector = "s3-object-store",
      opt_in_env = "SEAGLASS_S3_LIVE_SMOKE=1",
      absent_credentials_status = "unsupported_or_skipped_without_support_claim",
      benchmark_profiles = ["nyc-tlc-bounded-object"],
      benchmark_opt_in_envs = ["SEAGLASS_S3_NYC_TLC_LIVE=1"],
      redacted_evidence = ["endpoint_hash", "region_hash", "bucket_hash", "prefix_hash", "credential_ref_hash"],
    },
    {
      connector = "mysql-database",
      opt_in_env = "SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE=1",
      absent_credentials_status = "unsupported_or_skipped_without_support_claim",
      benchmark_profiles = [],
      benchmark_opt_in_envs = [],
      redacted_evidence = ["endpoint_hash", "database_hash", "user_hash", "credential_ref_hash"],
    },
    {
      connector = "http-webhook",
      opt_in_env = "SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1",
      absent_credentials_status = "unsupported_or_skipped_without_support_claim",
      benchmark_profiles = [],
      benchmark_opt_in_envs = [],
      redacted_evidence = ["endpoint_hash", "url_hash", "credential_ref_hash", "delivery_identity_hash"],
    },
  ],
  required_evidence_fields = ["connector", "command", "revision", "result", "profile", "row_count", "duration_ms", "redacted_evidence"],
  forbidden_evidence_fields = ["password", "secret", "token", "authorization", "cookie", "connection_string"],
} | LiveExternalIntegrationGates
