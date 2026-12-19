// RT-6: bounded caches for parsed validation expressions and compiled regexes.
//
// The row-level validation adapter parsed SQL and compiled LIKE / MATCHES
// regexes on every row. Both are now cached in bounded maps with
// deterministic eviction (clear-and-insert on overflow). Results are
// identical to uncached evaluation; only the repeated parse/compile cost is
// removed.
//
// r[impl common-infrastructure.regex-cache-owner]

pub(crate) mod cache {
    const MAX_PARSED_ENTRIES: usize = 256;
    const MAX_PATTERN_ENTRIES: usize = 256;

    struct EvalCache {
        // Lock order: parsed before patterns; current operations acquire only one lock.
        parsed: std::sync::Mutex<
            std::collections::BTreeMap<String, std::sync::Arc<crate::engine::ParsedExpr>>,
        >,
        // Case modes share one budget; hits borrow the pattern without allocating a key.
        patterns:
            std::sync::Mutex<[std::collections::BTreeMap<String, std::sync::Arc<regex::Regex>>; 2]>,
    }

    static CACHE: std::sync::LazyLock<EvalCache> = std::sync::LazyLock::new(|| EvalCache {
        parsed: std::sync::Mutex::new(std::collections::BTreeMap::new()),
        patterns: std::sync::Mutex::new(std::array::from_fn(|_| std::collections::BTreeMap::new())),
    });

    /// Deterministic bounded insertion: clear-and-insert at capacity.
    fn insert_bounded<K: Ord, V>(
        map: &mut std::collections::BTreeMap<K, V>,
        key: K,
        value: V,
        cap: usize,
    ) {
        if map.len() >= cap {
            map.clear();
        }
        map.insert(key, value);
    }

    /// Cache by original source text; normalize and parse only on a miss.
    pub(crate) fn cached_parse(
        expression: &str,
    ) -> crate::error::Result<std::sync::Arc<crate::engine::ParsedExpr>> {
        debug_assert!(MAX_PARSED_ENTRIES > 0);
        let mut map = CACHE
            .parsed
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        debug_assert!(map.len() <= MAX_PARSED_ENTRIES);
        if let Some(existing) = map.get(expression) {
            return Ok(std::sync::Arc::clone(existing));
        }
        let normalized = crate::engine::normalizer::normalize(expression);
        let parsed = crate::engine::sqlparser_bridge::parse_expression(&normalized)?;
        let parsed = std::sync::Arc::new(parsed);
        insert_bounded(
            &mut map,
            expression.to_owned(),
            std::sync::Arc::clone(&parsed),
            MAX_PARSED_ENTRIES,
        );
        debug_assert!(map.len() <= MAX_PARSED_ENTRIES);
        Ok(parsed)
    }

    /// Return a cached compiled pattern, compiling and caching on miss.
    pub(crate) fn cached_regex(
        pattern: &str,
    ) -> crate::error::Result<std::sync::Arc<regex::Regex>> {
        cached_regex_with_flags(pattern, false)
    }

    pub(crate) fn cached_regex_with_flags(
        pattern: &str,
        case_insensitive: bool,
    ) -> crate::error::Result<std::sync::Arc<regex::Regex>> {
        debug_assert!(MAX_PATTERN_ENTRIES > 0);
        let mut maps = CACHE.patterns.lock().unwrap_or_else(|poison| poison.into_inner());
        let mode = usize::from(case_insensitive);
        debug_assert!(maps.iter().map(std::collections::BTreeMap::len).sum::<usize>() <= MAX_PATTERN_ENTRIES);
        if let Some(existing) = maps[mode].get(pattern) {
            return Ok(std::sync::Arc::clone(existing));
        }
        let compiled = regex::RegexBuilder::new(pattern)
            .case_insensitive(case_insensitive)
            .build()
            .map_err(|error| {
                crate::error::ExpressionError::SyntaxError(format!("Invalid regex pattern: {error}"))
            })?;
        let compiled = std::sync::Arc::new(compiled);
        if maps.iter().map(std::collections::BTreeMap::len).sum::<usize>() >= MAX_PATTERN_ENTRIES {
            for map in maps.iter_mut() {
                map.clear();
            }
        }
        maps[mode].insert(pattern.to_string(), std::sync::Arc::clone(&compiled));
        debug_assert!(maps.iter().map(std::collections::BTreeMap::len).sum::<usize>() <= MAX_PATTERN_ENTRIES);
        Ok(compiled)
    }

    #[cfg(test)]
    fn parsed_len() -> usize {
        CACHE.parsed.lock().map(|map| map.len()).unwrap_or(0)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parsed_cache_stays_within_entry_budget() {
            for value in 0..=MAX_PARSED_ENTRIES {
                cached_parse(&format!("age > {value}"))
                    .expect("generated scalar expression must parse");
            }

            assert!(parsed_len() <= MAX_PARSED_ENTRIES);
        }

        #[test]
        fn invalid_regex_fails_consistently() {
            let first = cached_regex("(").expect_err("invalid regex must fail");
            let second = cached_regex("(").expect_err("invalid regex must keep failing");

            assert_eq!(first.to_string(), second.to_string());
        }
    }
}
