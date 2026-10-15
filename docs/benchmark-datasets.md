# Datasets and benchmarks for testing Seaglass

This document lists verified sources of datasets and benchmarks that can test
Seaglass. Each entry states where the data lives, what it contains, and which
Seaglass capability it exercises. URLs were checked on 2026-08-21; the
Hugging Face entries in section F were re-verified on 2026-09-03.

Cairn changes and archives record the rail work for these sources. The TPC-H
correctness rail and the bounded validation corpus are wired. Large-scale and
connector rails remain opt-in lifecycle work.

Seaglass reads CSV, JSON, Parquet, and XML. It runs a Polars-backed SQL engine,
a transformation pipeline with validation, and connectors for local files,
PostgreSQL, S3, DuckDB, and HTTP webhook. Use this map to choose data that
matches the capability under test.

## Suggested test rails

| Rail | Data | Seaglass capability under test |
|---|---|---|
| Correctness | TPC-H scale 1 (official answers) | SQL engine, joins, aggregations, deterministic output |
| Correctness | BIRD-SQL / Spider databases | SQL breadth over real schemas, multi-table joins |
| Validation | bts-flights-weather | Data quality rules on real messy data |
| Validation | 1BRC small file | Parsing edge cases, type inference, fill-null |
| Scaling | 1BRC, ClickBench hits | Streaming, memory tracking, caching, batch limits |
| Connector S3 | nyc-tlc (RODA) | S3 connector end to end |
| Connector HTTP | ClickBench hits.csv.gz | HTTP webhook/downstream fetch paths |
| Connector Postgres | TPC-H loaded to Postgres | Postgres connector, read + pushdown |

## A. Relational correctness benchmarks

### A1. TPC-H scale 1 with official answers (top pick, wired)

Status: integrated as the `tpch sql correctness rail` in
`docs/full-test-harness.ncl`. The fetch harness lives at
`seaglass-script-tools/src/bin/fetch-tpch-scale1.rs`, the correctness test at
`seaglass-sql/tests/tpch_correctness.rs`, and the dialect support matrix at
`seaglass-sql/tests/tpch/SUPPORT_MATRIX.md`.
Source: `kunishou/tpch_tables_scale_1` on Hugging Face.

```
https://huggingface.co/datasets/kunishou/tpch_tables_scale_1
```

This repo is the polars-tpch benchmark. It contains:

- TPC-H tables at scale factor 1 as Parquet under `tables_scale_1/`:
  `customer.parquet`, `lineitem.parquet` (182 MB), `nation.parquet`,
  `orders.parquet` (40 MB), `part.parquet`, `partsupp.parquet` (31 MB),
  `region.parquet`, `supplier.parquet`.
- The 22 official TPC-H query files as SQL under `tpch-dbgen/queries/`.
- Official validated answers under `tpch-dbgen/answers/q1.out` to `q22.out`.
- Polars queries in Rust (`polars_queries_rust/src/q1.rs` to `q22.rs`) and
  Python (`polars_queries/`).
- TPC-H dbgen source to generate any other scale factor.

Why this fits: Seaglass SQL registers Polars DataFrames as tables. Each TPC-H
query can run against the Parquet tables with `seaglass-sql`, then compare to
the official answer file. The Rust Polars queries show the query shapes that
Polars supports, so they mark the SQL surface Seaglass can use. This is the
strongest correctness test available because the answers are authoritative.

Fetch:

```
git clone https://huggingface.co/datasets/kunishou/tpch_tables_scale_1
```

### A2. BIRD-SQL dev

Sources:

```
https://huggingface.co/datasets/birdsql/bird_sql_dev_20251106
https://huggingface.co/datasets/xu3kev/BIRD-SQL-data-train
https://github.com/AlibabaResearch/DAMO-ConvAI/tree/main/bird
```

BIRD-SQL is a text-to-SQL benchmark over real-world databases. The dev set has
about 1.5k questions over real database schemas. The databases themselves are
SQLite files in the official repo. The Hugging Face mirrors hold the
question/SQL pairs as Parquet, not the raw databases.

Why this fits: the schemas are real and varied, with joins and aggregations
over many tables. Use the databases to test SQL breadth and multi-table joins,
including databases Seaglass has never seen.

Rail status: wired. The bounded `california_schools` subset is pinned by
`docs/fixtures/bird-sql-dev/manifest.json` and verified by
`seaglass-sql/tests/bird_parity.rs` against SQLite-sealed answers; see
`seaglass-sql/tests/bird/SUPPORT_MATRIX.md`. Fetch with
`cargo run -p seaglass-script-tools --bin fetch-bird-sql-dev`.

### A2.5 DataFusion sqllogictest corpus (wired)

Status: integrated as the `sqllogictest conformance corpus rail` in
`docs/full-test-harness.ncl`. The fetch harness lives at
`seaglass-script-tools/src/bin/fetch-sqllogictest-corpus.rs`, the conformance
test at `seaglass-sql/tests/sqllogictest_conformance.rs`, and the record-level
support matrix at `seaglass-sql/tests/sqllogictest/SUPPORT_MATRIX.md`.
Source: the Apache DataFusion sqllogictest test files.

```
https://github.com/apache/datafusion/tree/main/datafusion/sqllogictest/test_files
```

A curated five-file subset (`nvl2`, `nullif`, `intersection`, `join_only`,
`same_column_name_cross_join`) is pinned at upstream revision
`c6999963455dae90f11130031ce8ee7d6add2c32` behind a BLAKE3 manifest. The rail
parses each file with the standard `sqllogictest` crate, executes records
through the public engine (with adapter-side materialization of
`CREATE TABLE ... AS VALUES` setup), and classifies every record as pass,
intentional error, or deferred with a named reason. This complements the BIRD
standard-SQL coverage with third-party conformance records; deferred reasons
document dialect gaps instead of hiding them.

Fetch:

```
cargo run -p seaglass-script-tools --bin fetch-sqllogictest-corpus
```

### A3. Spider (Text-to-SQL)

Sources:

```
https://huggingface.co/datasets/xlangai/spider
https://github.com/taoyang/spider
```

Spider holds 200 training databases and 20 dev databases across many domains.
The Hugging Face mirror has the question/SQL pairs. The raw SQLite databases
are in the official repo.

Why this fits: same use as BIRD-SQL. Start with the 20 dev databases for a
bounded, reproducible SQL corpus.

## B. Validation and parsing corpora

### B1. bts-flights-weather (bounded validation rail wired)

Status: the opt-in rail uses two 64-row Parquet slices from the pinned 2020
partition. The fetch tool is
`seaglass-script-tools/src/bin/fetch-validation-corpus.rs`; the typed manifest
is `docs/fixtures/validation-corpus/manifest.ncl`; rule-count tests are in
`seaglass-validation/tests/benchmark/validation/corpus.rs`.

Source:

```
https://huggingface.co/datasets/Arimancy/bts-flights-weather
```

US domestic flights joined to observed airport weather (2019 to 2025) in
Parquet, 10M+ rows, cc-by-4.0. The data is real and messy: airport codes,
delays, weather values with gaps.

Why this fits: real-world quality problems (missing values, inconsistent
codes, outlier timestamps) exercise the validation engine, deduplication,
fills, and type inference. The dataset documents its own quality decisions.

### B2. 1BRC (One Billion Row Challenge; bounded parsing rail wired)

Status: the opt-in parsing rail verifies a pinned upstream source fetched by the operator. Strict and lenient parsing behavior is covered by ordinary contract fixtures in `seaglass-data-io/tests/benchmark/validation/corpus.rs`; no upstream sample rows are distributed in the public checkout. The scale catalog registers the default-off `1brc-full` profile with explicit row, byte, time, and memory caps.

Sources:

```
https://huggingface.co/datasets/nietras/1brc.data
https://github.com/gunnarmorling/1brc
```

The challenge data is `measurements.txt`: one billion lines, each a station
name and a temperature measurement, about 13 GB. The official repo includes a
seeded `measurements.txt` at 10,000 rows for smoke tests and a generator for
any size.

Why this fits: the small file tests parsing edge cases and type inference.
The billion-row file tests streaming ingestion, memory tracking, caching, and
batch behavior under real load. The official repo defines an expected answer
format (per-station min/mean/max), so results are checkable.

## C. Large-scale performance data

### C1. ClickBench hits (opt-in scale profile wired)

Status: `clickbench-hits-parquet` is registered in
`docs/benchmark-scale-profiles.ncl`. It requires a local BLAKE3 sidecar-sealed
cache and explicit scale-run opt-in.

Sources:

```
https://github.com/ClickHouse/ClickBench
https://datasets.clickhouse.com/hits_compatible/hits.csv.gz
https://datasets.clickhouse.com/hits_compatible/hits.tsv.gz
https://datasets.clickhouse.com/hits_compatible/hits.json.gz
https://datasets.clickhouse.com/hits_compatible/hits.parquet
```

ClickBench is the ClickHouse analytical benchmark. The hits dataset is real
anonymized web traffic: about 100M rows, 14 GB as Parquet, 7.9 GB as gzipped
CSV. The repo has 43 queries plus the CSV/TSV/JSON/Parquet fixture formats.

Why this fits: broad column set, many high-cardinality string columns, and
sizes that force real decisions about streaming and memory. The CSV form is a
good streaming-ingestion workload; the Parquet form tests columnar reads.
The queries are the canonical analytical SQL set.

### C2. OpenAlex (opt-in bounded-subset profile wired)

Status: `openalex-works-subset` is registered in
`docs/benchmark-scale-profiles.ncl`. It remains default-off and requires a
local BLAKE3 sidecar-sealed subset.

Source:

```
https://huggingface.co/datasets/Mearman/OpenAlex
```

Mirror of the OpenAlex scholarly metadata snapshot: 250M+ works, 100M+
authors, CC0. Sizes reach the 10B-1T row bands.

Why this fits: tests very large tabular volume and wide schemas. Use for
large-scale filtering, JOINs across entity subsets, and caching stress, not
for fast unit feedback.

## D. Connector targets

### D1. nyc-tlc (default-off S3 live profile wired)

Status: `scripts/check-s3-nyc-tlc-live.sh` reads a one-mebibyte capped range
under the reviewed `trip data/` key class only after
`SEAGLASS_S3_NYC_TLC_LIVE=1`. Receipts contain hashes and bounded row counts,
not endpoint, key, or credential material.

Sources:

```
https://registry.opendata.aws/nyc-tlc/
s3://nyc-tlc/trip data/
```

NYC Taxi and Limousine trip record data, public S3, no credentials, in CSV and
Parquet forms.

Why this fits: it is the direct end-to-end test for the S3 connector. The
bucket layout uses folders with YYYY/MM subpaths, which also exercises path
handling and listing. Start with a single monthly Parquet file.

### D2. TPC-H to a local Postgres (default-off live profile wired)

Status: `scripts/check-postgres-tpch-live.sh` owns setup and teardown of four
bounded TPC-H-shaped tables after `SEAGLASS_POSTGRES_TPCH_LIVE=1`. It verifies
reviewed row counts and emits a redacted receipt.

Generate TPC-H CSV with dbgen (already shipped in the A1 repo), load the
`orders`, `customer`, `lineitem`, and `supplier` tables into a local
Postgres, then read them through the Postgres connector.

Why this fits: the Postgres connector needs a relational corpus with real
types and referential shape. This provides it with authoritative TPC-H row
counts.

## E. Notes and limits

- The Seaglass SQL engine is Polars SQL dialect. It does not accept every
  TPC-H or ClickBench query unchanged. The `polars_queries_rust` files in
  A1 define which TPC-H query shapes run on Polars; adapt queries that the
  dialect rejects instead of assuming a bug.
- The BIRD-SQL and Spider Hugging Face mirrors store question/SQL pairs as
  Parquet. Fetch the raw databases from the official GitHub repos. Only the
  databases exercise relational joins.
- 1BRC files from `nietras/1brc.data` are not identical to the official
  `measurements.txt`; the generator is not seeded. Use one source at a time
  so result comparisons stay valid.
- Prefer the small-scale entries (TPC-H scale 1, BIRD dev, Spider dev, 1BRC
  small file) for correctness and validation runs. Use the large entries
  (1BRC full, ClickBench, OpenAlex) only for performance runs in CI where
  time and disk are allocated.
- Public availability is not blanket redistribution permission. Dataset terms
  include non-commercial restrictions and unresolved upstream licenses; review
  each dataset's license and attribution requirements before shipping derived
  corpora. The repository's AGPL-3.0-or-later first-party code license does not
  relicense these datasets; earlier MIT code grants did not do so either.

## F. Hugging Face managed sources

The source catalog describes opt-in fetches for tests and stress work. No offline slices or training/sample payloads are committed in the public checkout. Operators may fetch full files and scale data with `cargo run -p seaglass-script-tools --bin fetch-hf-sources` into `target/benchmark-data/hf-sources/`, verified against `docs/fixtures/hf-sources/manifest.json`. Add `--include-xl` only when the multi-gigabyte entries are required and approved.

| Source | License | Format | Size | Content | Use |
|---|---|---|---|---|---|
| `rasinmuhammed/ecommerce-analytics-sql-evaluation` | MIT | CSV + JSONL | 0.85 MB | customers, orders, gold SQL with answers | bounded SQL correctness, examples |
| `mindweave/bank-transactions-us` | CC BY-NC 4.0 | CSV (5 tables) | 0.7 MB | ERP-shaped accounting tables with running balance | multi-table SQL, reconciliation validation |
| `gretelai/synthetic_pii_finance_multilingual` | Apache-2.0 | Parquet | 27 MB | synthetic finance documents, PII spans, quality scores | text rules, list dtypes, Parquet |
| `gretelai/symptom_to_diagnosis` | Apache-2.0 | JSONL | 0.2 MB | symptom description to diagnosis | JSONL ingestion, text normalization |
| `t4tiana/store-sales-time-series-forecasting` | Kaggle | CSV (121 MB train) | 121 MB | 3,000,888 retail sales rows, 6 tables | scale rail `hf-store-sales-train`, streaming |
| `electricsheepafrica/Nigerian-Financial-Transactions-and-Fraud-Detection-Dataset` | upstream | CSV | 1.9 GB | ~24 M rows, 45 columns, fraud labels | scale rail `hf-ngn-fraud-v2`, XL stress |
| `kevykibbz/ecommerce-behavior-data-from-multi-category-store_oct-nov_2019` | upstream | CSV | 14.8 GB | ~150 M click/order events | scale rail `hf-ecommerce-behavior`, XL streaming |

### F1. Distribution boundary

Dataset metadata, provenance contracts, and generic command syntax are retained. Third-party rows, copied slices, and companion demonstration pipelines are not distributed. Fetching is explicit and remains subject to upstream license and data-use terms.

### F2. Scale profiles

`hf-store-sales-train`, `hf-ngn-fraud-v2`, and `hf-ecommerce-behavior` are
registered in `docs/benchmark-scale-profiles.ncl` as opt-in sidecar-sealed
profiles. Fetch the file, then seal the cache before the first run:

```sh
cargo run -p seaglass-script-tools --bin fetch-hf-sources [--include-xl]
b3sum target/benchmark-data/hf-sources/store-sales/train.csv \
  | awk '{print $1}' > target/benchmark-data/hf-sources/store-sales/train.blake3
cargo run -p seaglass-script-tools --bin run-benchmark-scale-rail \
  --profile hf-store-sales-train --opt-in \
  --receipt target/benchmark-scale/hf-store-sales-train.json
```

Scale receipts must be collected against the operator's exact downloaded content and target revision; historical replay results are not evidence for this public checkout.

### F3. Claim boundary

Row counts and byte sizes are observed values, not guarantees. Licenses marked
`upstream` were not precise in the dataset card; check the upstream README
before redistributing derived works beyond Seaglass internal use.
