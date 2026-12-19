# Support matrix: DataFusion sqllogictest conformance subset

One row per curated record. Classes: `pass`, `intentional-error`, `deferred`.
Deferred reasons name the unsupported dialect construct.

| record | class | reason |
|---|---|---|
| intersection.slt:18 | deferred | setup construct not supported: CREATE |
| intersection.slt:21 | pass |  |
| intersection.slt:27 | pass |  |
| intersection.slt:33 | deferred | table not registered by the rail fixture set |
| intersection.slt:41 | deferred | table not registered by the rail fixture set |
| join_only.slt:18 | deferred | unsupported record construct: include |
| join_only.slt:21 | deferred | setup construct not supported: RESET |
| nullif.slt:100 | pass |  |
| nullif.slt:105 | pass |  |
| nullif.slt:110 | pass |  |
| nullif.slt:115 | intentional-error | engine rejected: Evaluation error: select execution failed: conversion from `str` to `i32` failed in column 'b' for 1 out of 1 values: ["a"] |
| nullif.slt:118 | pass |  |
| nullif.slt:123 | pass |  |
| nullif.slt:128 | pass |  |
| nullif.slt:133 | pass |  |
| nullif.slt:138 | pass |  |
| nullif.slt:141 | pass |  |
| nullif.slt:148 | pass |  |
| nullif.slt:153 | pass |  |
| nullif.slt:158 | pass |  |
| nullif.slt:163 | pass |  |
| nullif.slt:168 | pass |  |
| nullif.slt:173 | pass |  |
| nullif.slt:18 | pass |  |
| nullif.slt:180 | pass |  |
| nullif.slt:191 | pass |  |
| nullif.slt:199 | pass |  |
| nullif.slt:207 | pass |  |
| nullif.slt:34 | pass |  |
| nullif.slt:45 | pass |  |
| nullif.slt:56 | pass |  |
| nullif.slt:67 | pass |  |
| nullif.slt:78 | pass |  |
| nullif.slt:90 | pass |  |
| nullif.slt:95 | pass |  |
| nvl2.slt:107 | pass |  |
| nvl2.slt:112 | pass |  |
| nvl2.slt:117 | pass |  |
| nvl2.slt:35 | pass |  |
| nvl2.slt:51 | pass |  |
| nvl2.slt:62 | pass |  |
| nvl2.slt:73 | pass |  |
| nvl2.slt:84 | pass |  |
| nvl2.slt:95 | pass |  |
| same_column_name_cross_join.slt:21 | pass |  |
| same_column_name_cross_join.slt:24 | pass |  |
| same_column_name_cross_join.slt:27 | pass |  |
| same_column_name_cross_join.slt:30 | pass |  |
| same_column_name_cross_join.slt:33 | pass |  |
| same_column_name_cross_join.slt:36 | pass |  |
| same_column_name_cross_join.slt:39 | pass |  |
| same_column_name_cross_join.slt:47 | pass |  |
| same_column_name_cross_join.slt:54 | pass |  |
| same_column_name_cross_join.slt:60 | pass |  |
