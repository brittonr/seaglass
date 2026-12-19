#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::missing_const_fn,
        tigerstyle::ambiguous_params,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::assertion_density,
        tigerstyle::ambient_env,
        reason = "integration test binary name is cargo-controlled; the rail intentionally buffers whole query results and fixed-width answer files before row-by-row comparison, its helpers allocate Strings through external APIs, positional actual-versus-expected token pairs read clearly at their call sites, fallible Result propagation replaces assertions in comparison helpers, and fixture location, strictness, and sample-output overrides are deliberate shell-boundary environment inputs"
    )
)]
#![allow(dead_code)]
//! DuckDB cross-engine differential execution rail.
//!
//! Executes the pinned TPC-H scale-1 corpus through TWO independent SQL
//! engines: the Seaglass Polars-backed engine and DuckDB. Each supported
//! query is admitted as one differential case; the two engine results are
//! admitted as independent-backend observations through
//! `differential-execution-core`, compared pairwise, and both classified
//! against the pinned HF oracle (21 queries) or the TPC-H v2.17.2
//! qualification sample (q17). The pass verdict requires agreement AND
//! exact oracle matches on both sides. A forced divergence must be detected.
//!
//! The rail normalizes every crossing engine cell under the same
//! `answer-grid-snap-v1` rules as the TPC-H rail: cells that match their
//! reference token snap onto it so equivalent values carry identical
//! canonical bytes, and non-matching cells stay raw so a divergence remains
//! visible at the byte surface.
//!
//! Cross-engine agreement establishes parity only. It does not prove
//! correctness or attribute which engine is wrong.
//!
//! Run:
//!   cargo run -p seaglass-script-tools --bin fetch-tpch-scale1
//!   CARGO_TARGET_DIR=$PWD/target RUSTC_WRAPPER= cargo test -p seaglass-sql \
//!     --test duckdb_differential -- --nocapture

use seaglass_sql::engine::SqlEngine;

const ENV_FIXTURE_DIR: &str = "SEAGLASS_TPCH_FIXTURE_DIR";
const ENV_REQUIRE_FIXTURES: &str = "SEAGLASS_TPCH_REQUIRE";
const ENV_WRITE_SAMPLES_DIR: &str = "SEAGLASS_TPCH_WRITE_SAMPLES_DIR";
const REQUIRE_VALUE: &str = "1";
const DEFAULT_CACHE_RELPATH: &str = "target/benchmark-data/tpch-sf1";
const LIFECYCLE_MARKER_DIR: &str = ".cairn";

const TABLES_DIR_NAME: &str = "tables";
const ANSWERS_DIR_NAME: &str = "answers";

/// (table name, parquet file name) pairs registered with both engines.
const TABLE_FILES: [(&str, &str); 8] = [
    ("customer", "customer.parquet"),
    ("lineitem", "lineitem.parquet"),
    ("nation", "nation.parquet"),
    ("orders", "orders.parquet"),
    ("part", "part.parquet"),
    ("partsupp", "partsupp.parquet"),
    ("region", "region.parquet"),
    ("supplier", "supplier.parquet"),
];

const DUCKDB_BACKEND_NAME: &[u8] = b"duckdb-sql-engine";

include!("tpch/queries.rs");
include!("tpch/compare.rs");
include!("tpch/differential.rs");

include!("duckdb_differential/setup.rs");
include!("duckdb_differential/query.rs");
include!("duckdb_differential/decode.rs");

#[cfg(test)]
#[path = "duckdb_differential/fixtures.rs"]
mod fixtures;
