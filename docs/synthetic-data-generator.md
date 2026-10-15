# Synthetic data generator

`seaglass-cli generate-data` creates bounded deterministic CSV input rows for simple Seaglass pipeline/schema contracts. The v1 surface is intended for local fixtures, demos, and validation/regression evidence.

Supported subset:

- explicit `SyntheticDatasetSpec` JSON via `--schema`, or best-effort pipeline inference via `--pipeline`;
- primitive columns: string, integer, float, boolean, and date;
- bounded integer/float ranges, string enums, date ranges, and nullability;
- `--rows`, `--seed`, and `--mode valid|edge|invalid`;
- CSV output and machine-readable summary JSON;
- deterministic replay for the same spec, seed, rows, and mode.

Non-goals: joins, aggregates, full SQL schema solving, Parquet/non-CSV fixtures, distributed/remote generation, public-production readiness, SLA/customer-release claims, and broad pipeline output synthesis.

Example:

```bash
seaglass-cli generate-data \
  --schema target/synthetic-data-generator-check/schema.json \
  --rows 8 \
  --seed 42 \
  --mode valid \
  --out target/synthetic-data-generator-check/valid.csv \
  --summary-json target/synthetic-data-generator-check/summary.json
```

Run `scripts/check-synthetic-data-generator.sh` to verify deterministic replay, valid/edge/invalid modes, and fail-closed rejection of unsupported output formats.
Run `scripts/check-synthetic-data-owner-boundary.sh` to audit the provider/consumer dependency and source-module boundary. Run `scripts/check-synthetic-readiness-evidence.sh` to execute bounded generation and provider/pipeline/CLI runtime checks and emit a JSON receipt with observed test counts and content digests. These local checks do not establish production readiness or hosted service availability.

The owner guard checks the local Cargo dependency direction, provider module export, and declarations of existing provider-owned fixture-policy APIs throughout pipeline/CLI runtime Rust modules. It allows adapters importing those APIs; it is not a universal detector for newly named fixture policy, which still requires ownership review.
