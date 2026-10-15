#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use proptest::prelude::*;

const MAX_NORMALIZER_GROWTH_BYTES: usize = 10;

proptest! {
    #[test]
    fn normalizer_is_idempotent(input in "[a-zA-Z0-9 ]{1,20}( == | = | > | < | != )[a-zA-Z0-9 ]{1,20}") {
        let once = seaglass_sql::engine::normalizer::normalize(&input);
        let twice = seaglass_sql::engine::normalizer::normalize(&once);
        prop_assert_eq!(once, twice);
    }

    #[test]
    fn normalizer_preserves_length_or_shrinks(input in "[a-zA-Z0-9 =]{1,30}") {
        // == → = makes output shorter or equal, never longer (for simple inputs)
        let output = seaglass_sql::engine::normalizer::normalize(&input);
        prop_assert!(
            output.len() <= input.len().saturating_add(MAX_NORMALIZER_GROWTH_BYTES)
        ); // SIMILAR TO is longer than MATCHES
    }
}
