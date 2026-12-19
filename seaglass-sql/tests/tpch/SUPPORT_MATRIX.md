# TPC-H scale-1 dialect support matrix

Status of the 22 TPC-H queries against the Seaglass SQL engine
(Polars-backed translator) on the pinned scale-1 fixture set. The correctness
rail (`seaglass-sql/tests/tpch_correctness.rs`) executes every query and
compares q1–q16/q18–q22 to the pinned HF answers, and q17 to the TPC-H
qualification output described below, under the same comparison rules.

Pinned source: `kunishou/tpch_tables_scale_1` revision
`9c4692152388c198138a865af044a1b3e86e07db`; the checked-in
`docs/fixtures/tpch-scale1/manifest.json` has raw BLAKE3 digest
`d0aab66da8639baa384684dc674d8fd617202aea115bb24bb71347b705567592`.
Its entries pin the exact domain-separated BLAKE3-256 digests of all eight
upstream Parquet tables, eight converted tables, 22 queries, and 22 HF answer
artifacts. q17's HF answer artifact remains pinned for audit, not comparison.

## Supported (rail-enforced)

| Query | Adaptation notes |
| --- | --- |
| q1 | `:1` = 90 days; native `DATE 'x'` literal syntax |
| q2 | 15 / `BRASS` / `EUROPE`; standard correlated `min(ps_supplycost)` subquery; `limit 100` |
| q3 | `:1` = `1995-03-15`, segment `BUILDING`; native date literal; `limit 10` per answer file |
| q4 | 1993-07-01 quarter; distinct qualifying lineitem order keys implement `EXISTS` without multiplying order counts |
| q5 | `ASIA`, 1994 calendar year; explicit six-table equality joins |
| q6 | date `1994-01-01`, discount `0.06`, quantity `< 24` |
| q7 | `FRANCE` / `GERMANY`; grouped `YEAR(l_shipdate)` and joined nation aliases |
| q8 | `BRAZIL` / `AMERICA` / `ECONOMY ANODIZED STEEL`; grouped conditional national share |
| q9 | part name contains `green`; grouped profit expression and supplier/partsupp equality keys |
| q10 | window `1993-10-01`..`1994-01-01`; `limit 20` per answer file |
| q11 | `GERMANY`, 0.0001 threshold; standard HAVING scalar subquery |
| q12 | window `1994-01-01`..`1995-01-01` (upstream uses a one-year interval); shipmodes `MAIL`, `SHIP` |
| q13 | standard left outer join with the comment filter in `ON`, preserving customers with zero qualifying orders |
| q14 | window `1995-09-01`..`1995-10-01` |
| q15 | 1996 first quarter; supplier revenue CTE joined to global maximum |
| q16 | standard `NOT IN (SELECT ...)`; eight pinned sizes; 18,314 rows compared in bounded ordered chunks |
| q17 | `Brand#23` / `MED BOX`; grouped per-part average replaces the correlated subquery; compared against TPC-H v2.17.2 §2.4.17.4–5 qualification output, not the conflicting HF answer artifact |
| q18 | standard `IN (SELECT ... HAVING ...)` text; `limit 100`; explicit `o_orderdat` / `col6` aliases reproduce the answer file's truncated/generated six-column header |
| q19 | three disjunctive brand, package, quantity ladders with common shipping predicates |
| q20 | `forest%` parts, 1994 shipments, `CANADA`; distinct qualifying supplier keys |
| q21 | `SAUDI ARABIA`; per-order late-supplier status implements paired `EXISTS` / `NOT EXISTS`; `limit 100` |
| q22 | seven phone prefixes; positive-balance global average and left anti-join for customers without orders |

The verified `SEAGLASS_TPCH_REQUIRE=1` correctness rail passed all 22
references (21 HF answers plus the distinct TPC q17 validation sample).
The supplemental q17 check passed 587 matched lines, `2438842.38` total,
and `348406.05428571434` annualized Seaglass result.

q1, q2, q4, q5, q7, q8, q9, q11, q13, q16, q17, q18, q19, q20, q21, and q22
run as the standard TPC-H texts (comma joins with WHERE join predicates,
`date - interval` arithmetic, correlated `EXISTS`/`NOT EXISTS`, correlated scalar subqueries,
`IN`/`NOT IN (SELECT ...)`, a HAVING scalar subquery, and a filtered left outer
join); q3, q6, q10, q12, q14, and q15 use the standard date-interval and discount-bound
forms; q15 states its revenue view as a CTE.

## Cross-engine differential support (DuckDB)

The `duckdb_differential` rail (`seaglass-sql/tests/duckdb_differential.rs`)
executes all 22 queries through Seaglass and DuckDB as independent backends.
Both must agree and independently match the same reference as the correctness
rail: the pinned HF answer for 21 queries and the TPC validation sample for
q17. The verified `SEAGLASS_TPCH_REQUIRE=1` host run passed 22/22
independent cases, including q17's TPC-standard validation output.

| Query | Engine | DuckDB | Cross-engine verdict |
| --- | --- | --- | --- |
| q1 | supported | supported | Agreement + ExactMatch both sides |
| q2 | supported | supported | Agreement + ExactMatch both sides |
| q3 | supported | supported | Agreement + ExactMatch both sides |
| q4 | supported | supported | Agreement + ExactMatch both sides |
| q5 | supported | supported | Agreement + ExactMatch both sides |
| q6 | supported | supported | Agreement + ExactMatch both sides |
| q7 | supported | supported | Agreement + ExactMatch both sides |
| q8 | supported | supported | Agreement + ExactMatch both sides |
| q9 | supported | supported | Agreement + ExactMatch both sides |
| q10 | supported | supported | Agreement + ExactMatch both sides |
| q11 | supported | supported | Agreement + ExactMatch both sides |
| q12 | supported | supported | Agreement + ExactMatch both sides |
| q13 | supported | supported | Agreement + ExactMatch both sides |
| q14 | supported | supported | Agreement + ExactMatch both sides |
| q15 | supported | supported | Agreement + ExactMatch both sides |
| q16 | supported | supported | Agreement + ExactMatch both sides |
| q17 | supported | supported | Agreement + ExactMatch both sides against TPC validation output |
| q18 | supported | supported | Agreement + ExactMatch both sides |
| q19 | supported | supported | Agreement + ExactMatch both sides |
| q20 | supported | supported | Agreement + ExactMatch both sides |
| q21 | supported | supported | Agreement + ExactMatch both sides |
| q22 | supported | supported | Agreement + ExactMatch both sides |

Procedure: the two engine cell surfaces use the same `answer-grid-snap-v1`
normalizer; matching representations snap to shared canonical bytes, and
non-matching cells stay raw so a divergence remains visible at the byte
surface. `admit_independent_backends` rejects single- or duplicate-backend
runs before any comparison.

## Q17: TPC validation reference, distinct from the HF artifact

TPC Benchmark™ H (Decision Support) Standard Specification Revision 2.17.2 (21 April 2017),
© 1993–2017 Transaction Processing Performance Council. Copied by permission
of the Transaction Processing Performance Council for dissemination of TPC
material. [TPC specification PDF, printed p. 57, §2.4.17.4–5](https://www.tpc.org/tpc_documents_current_versions/pdf/tpc-h_v2.17.2.pdf),
SHA-256 `4671013fab77e71b708c3048594e538957bc9d597299d91828b107d5fc43b581`.
Section 2.4.17.4 states: “For validation against the qualification database
the query must be executed using the following values for substitution
parameters and must produce the following output data:” Its required
substitution values are `Brand#23` and `MED BOX`; §2.4.17.5 labels the
display **Sample Output** and prints `AVG_YEARLY` = `348406.05`. This does
not claim that the HF answer artifact was issued by TPC. The TPC revision
history notes that v2.17.0 replaced an incorrect answer set with a verified
one.

`docs/fixtures/tpch-scale1/q17-tpc-validation.json` records the PDF
revision, URL, printed page, SHA-256, validation parameters, original HF
answer digest, and BLAKE3 digest of the separate
`q17-tpc-validation.out` reference fixture. Only the header case is adapted
from printed `AVG_YEARLY` to SQL alias `avg_yearly`; the numeric value is
copied unchanged. The fixture's digest/size are verified before either SQL
rail compares it. The pinned HF `answers/q17.out` **still says `348406.02`**,
with unchanged domain-separated digest
`b771386f2b3214b1642d7671df2070dd1666067f2177f1eab3260d47a640c7de`;
its source SQL digest is
`b5eb3b3abb5adb594b1d5d1640da401d594b4cdd907f9c0abe767cc8c70253d3`.
The HF artifact is retained, not relabeled as an official TPC answer, and
does not serve as q17's comparison oracle.

Independent DuckDB 1.5.6 executed the canonical correlated q17 on the pinned
upstream zstd and converted snappy Parquet, returning 587 matching rows and
`sum(l_extendedprice) = 2438842.38`, hence
`avg_yearly = 348406.0542857143`. Seaglass independently returns
`348406.05428571434`; both round to the TPC qualification sample `348406.05`
within the **unchanged** two-decimal comparison tolerance. Its bound at
`348406.05` is `0.00544840605`, versus a `0.0042857143` TPC difference and
`0.0342857143` HF difference: HF's `348406.02` does not match. The upstream
lineitem and part BLAKE3 digests are
`01e719ae7ac1294d22fa006f0307c992faa876f3919c4a95595678a2b22c3f91`
and `7f7c490c1ff29e17bf92cf58ae051a51b2784dd0bc0143e55bacedfcf0e52bb1`.

## Comparison rules

- Result column order is asserted **positionally** against the selected
  reference header before any value comparison; a mismatch prints both
  sequences and fails the query.
- After the positional assertion, result cells are matched to reference
  columns by name for diagnostic clarity during row comparison.
- Numeric cells compare with the unchanged tolerance of
  `max(0.000001, 0.51 * 10^-k)` plus `1e-9` relative, where `k` is the
  decimal places in the expected token. This honors fixed-decimal rounding
  without treating HF's `348406.02` as matching TPC's `348406.05`.
- Datetime cells compare as dates (` 00:00:00` suffixes are stripped).
- Text cells compare whitespace-trimmed: the fixed-width answer format
  cannot preserve leading spaces in values such as `c_comment`.
- Row order must match the reference fixture exactly; multirow queries carry
  explicit `order by` clauses matching their reference ordering.
- Differential observations retain a one-mebibyte byte bound. Large ordered
  answers are admitted in consecutive windows of at most 1,000 rows under
  the same query/answer case identity; every row and its original position
  remains compared.

## Fixture integrity

The fixture fetch harness (`seaglass-script-tools/src/bin/fetch-tpch-scale1.rs`)
verifies all 60 cached HF artifacts against the checked-in BLAKE3 manifest.
Run its `--verify-only` mode before the SQL rail: the SQL test reads the cache
but does not rehash each HF artifact. Both SQL rails separately hash-check
the checked-in TPC q17 reference against its own manifest. Upstream Parquet
tables are zstd-compressed,
which the patched Polars stack cannot decode (zstd C libraries break wasm32
cross-compiles), so the pinned `polars==1.32.0` converter derives
snappy-compressed copies, with both digests pinned in the manifest.

The verified `cargo run --offline -p seaglass-script-tools --bin fetch-tpch-scale1 -- --verify-only`
run checked all 60 cached manifest entries, including `answers/q17.out`.
Running the same converter through `uv run --with polars==1.32.0`
reproduced the manifest-pinned snappy digests after the legacy fetcher's
`uv --with` argument order was rejected by the installed `uv`.

The current Nix `workspace-nextest` check uses
`docs/fixtures/tpch-scale1/hf-fetch-sha256.json` to pin 52 original HF files,
the manifest, and the recursive fixed-output tree containing all 60 artifacts.
`flake.nix` separately SHA-256-pins the Polars 1.32.0 converter wheel.
The check verifies the sealed tree against the manifest before running
nextest with `SEAGLASS_TPCH_REQUIRE=1` and `SEAGLASS_TPCH_FIXTURE_DIR`
pointing to the Nix store. A new offline store
must first obtain the fixed-output inputs online or from a trusted substitute;
the checked Cargo execution itself uses only cached inputs.

The full current-source local `nix flake check --offline` returned success:
`target/flake-check-tpch-hermetic-final.log:7466-7468` records all 60
fixture files passing the checked-in BLAKE3 digest manifest;
`:103781-103787` records 22/22 correctness cases;
`:105712-105725` records 22/22 independent DuckDB comparisons and 7376/7376
nextest tests passing, with no TPC-H or DuckDB fixture skips. Both q17 rails
used the distinct TPC qualification sample while retaining the unmodified HF
`answers/q17.out` (`348406.02`) in the sealed tree for audit.
