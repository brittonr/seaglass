//! Function spellings that lower through an existing implementation.
//!
//! The planner, type checker, and Polars translator all key off the uppercased
//! function name, so aliases are canonicalized once at each entry point instead
//! of being repeated in every match arm.

/// Return the canonical spelling for an uppercased function name.
pub(crate) fn canonical_function_name(name: &str) -> &str {
    match name {
        "MEAN" => "AVG",
        "ARBITRARY" => "FIRST",
        "ARGMAX" => "ARG_MAX",
        "ARGMIN" => "ARG_MIN",
        "COUNTIF" => "COUNT_IF",
        "RANK_DENSE" => "DENSE_RANK",
        "ARRAY_DOT_PRODUCT" | "LIST_INNER_PRODUCT" | "ARRAY_INNER_PRODUCT" => "LIST_DOT_PRODUCT",
        "ARRAY_NEGATIVE_DOT_PRODUCT" | "LIST_NEGATIVE_INNER_PRODUCT" | "ARRAY_NEGATIVE_INNER_PRODUCT" => "LIST_NEGATIVE_DOT_PRODUCT",
        "ARRAY_DISTANCE" => "LIST_DISTANCE",
        "LIST_CROSS_PRODUCT" => "ARRAY_CROSS_PRODUCT",
        "ARRAY_COSINE_SIMILARITY" => "LIST_COSINE_SIMILARITY",
        "ARRAY_COSINE_DISTANCE" => "LIST_COSINE_DISTANCE",
        "KAHAN_SUM" => "FSUM",
        "SUMKAHAN" => "FSUM",
        "QUANTILE_DISC" => "PERCENTILE_DISC",
        "QUANTILE_CONT" => "PERCENTILE_CONT",
        _ => name,
    }
}
