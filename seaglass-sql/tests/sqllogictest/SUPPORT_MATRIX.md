# Support matrix: DataFusion sqllogictest conformance subset

One row per curated record. Classes: `pass`, `intentional-error`, `deferred`.
Deferred reasons name the unsupported dialect construct.

| record | class | reason |
|---|---|---|
| intersection.slt:18 | deferred | setup construct not supported: CREATE |
| intersection.slt:21 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| intersection.slt:27 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| intersection.slt:33 | deferred | table not registered by the rail fixture set |
| intersection.slt:41 | deferred | table not registered by the rail fixture set |
| join_only.slt:18 | deferred | unsupported record construct: include |
| join_only.slt:21 | deferred | setup construct not supported: RESET |
| nullif.slt:100 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:105 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:110 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:115 | deferred | expected upstream error but hit dialect gap: engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:118 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:123 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:128 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:133 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:138 | pass |  |
| nullif.slt:141 | deferred | engine rejected: Feature not supported: NULLIF is not supported by the current SQL engine: this registry/autocomplete function is not implemented in the Polars-backed expression... |
| nullif.slt:148 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:153 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:158 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:163 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:168 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:173 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:18 | pass |  |
| nullif.slt:180 | pass |  |
| nullif.slt:191 | deferred | engine rejected: Unknown function: ARROW_CAST |
| nullif.slt:199 | deferred | engine rejected: Unknown function: ARROW_CAST |
| nullif.slt:207 | deferred | engine rejected: Unknown function: ARROW_CAST |
| nullif.slt:34 | deferred | engine rejected: Feature not supported: NULLIF is not supported by the current SQL engine: this registry/autocomplete function is not implemented in the Polars-backed expression... |
| nullif.slt:45 | deferred | engine rejected: Feature not supported: NULLIF is not supported by the current SQL engine: this registry/autocomplete function is not implemented in the Polars-backed expression... |
| nullif.slt:56 | deferred | engine rejected: Feature not supported: NULLIF is not supported by the current SQL engine: this registry/autocomplete function is not implemented in the Polars-backed expression... |
| nullif.slt:67 | deferred | engine rejected: Feature not supported: NULLIF is not supported by the current SQL engine: this registry/autocomplete function is not implemented in the Polars-backed expression... |
| nullif.slt:78 | deferred | engine rejected: Feature not supported: NULLIF is not supported by the current SQL engine: this registry/autocomplete function is not implemented in the Polars-backed expression... |
| nullif.slt:90 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nullif.slt:95 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nvl2.slt:107 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nvl2.slt:112 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nvl2.slt:117 | deferred | engine rejected: Syntax error: SELECT requires a FROM clause |
| nvl2.slt:35 | pass |  |
| nvl2.slt:51 | deferred | engine rejected: Unknown function: NVL2 |
| nvl2.slt:62 | deferred | engine rejected: Unknown function: NVL2 |
| nvl2.slt:73 | deferred | engine rejected: Unknown function: NVL2 |
| nvl2.slt:84 | deferred | engine rejected: Unknown function: NVL2 |
| nvl2.slt:95 | deferred | engine rejected: Unknown function: NVL2 |
| same_column_name_cross_join.slt:21 | deferred | setup construct not supported: create |
| same_column_name_cross_join.slt:24 | deferred | setup construct not supported: create |
| same_column_name_cross_join.slt:27 | deferred | setup construct not supported: create |
| same_column_name_cross_join.slt:30 | deferred | setup construct not supported: insert |
| same_column_name_cross_join.slt:33 | deferred | setup construct not supported: insert |
| same_column_name_cross_join.slt:36 | deferred | setup construct not supported: insert |
| same_column_name_cross_join.slt:39 | deferred | engine rejected: Unsupported operation: unsupported table factor: (t1 CROSS JOIN t2) AS t |
| same_column_name_cross_join.slt:47 | deferred | engine rejected: Unsupported operation: unsupported table factor: (t1 CROSS JOIN t2) AS t |
| same_column_name_cross_join.slt:54 | deferred | engine rejected: Unsupported operation: unsupported table factor: (t1 CROSS JOIN t2) AS t |
| same_column_name_cross_join.slt:60 | deferred | engine rejected: Unsupported operation: unsupported table factor: (t1 CROSS JOIN t2) AS t |
