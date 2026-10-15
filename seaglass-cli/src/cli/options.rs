// src/bin/cli/options.rs

/// Imperative shell: creates execution options from CLI arguments and logs warnings.
#[allow(dead_code)]
pub fn execution(matches: &clap::ArgMatches) -> seaglass_runtime::ExecutionOptions {
    let Ok(options) = crate::cli::shell::runtime::ExecutionOptions::from_matches(matches) else {
        tracing::warn!("falling back to default execution options after CLI option parse failure");
        return seaglass_runtime::ExecutionOptions::new();
    };
    options.log_warnings();
    options.into_execution_options()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches_from(args: &[&str]) -> clap::ArgMatches {
        let app = crate::cli::app::create_cli_app();
        app.get_matches_from(args)
    }

    #[test]
    fn defaults_no_flags() {
        let m = matches_from(&["cli", "-p", "pipe.ncl", "-i", "in.csv", "-o", "out.csv"]);
        let opts = execution(&m);
        assert!(!opts.verbose);
        assert!(!opts.enable_cache);
        assert!(!opts.track_memory);
        assert!(!opts.dry_run);
        assert!(!opts.enable_streaming);
        assert!(!opts.enable_parallel);
        assert!(opts.fully_lazy_execution);
        assert!(opts.execution_timestamp.is_some());
        assert!(!opts.require_explicit_execution_timestamp);
    }

    #[test]
    fn verbose_flag() {
        let m = matches_from(&["cli", "-p", "p.ncl", "-i", "i.csv", "-o", "o.csv", "-v"]);
        let opts = execution(&m);
        assert!(opts.verbose);
    }

    #[test]
    fn dry_run_flag() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--dry-run",
        ]);
        let opts = execution(&m);
        assert!(opts.dry_run);
    }

    #[test]
    fn no_lazy_disables_lazy() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--no-lazy",
        ]);
        let opts = execution(&m);
        assert!(!opts.fully_lazy_execution);
    }

    #[test]
    fn cache_flag_creates_config() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--enable-cache",
        ]);
        let opts = execution(&m);
        assert!(opts.enable_cache);
        assert!(opts.cache_config.is_some());
    }

    #[test]
    fn cache_disabled_no_config() {
        let m = matches_from(&["cli", "-p", "p.ncl", "-i", "i.csv", "-o", "o.csv"]);
        let opts = execution(&m);
        assert!(opts.cache_config.is_none());
    }

    #[test]
    fn streaming_config_from_flags() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--enable-streaming",
            "--streaming-chunk-size",
            "5000",
        ]);
        let opts = execution(&m);
        assert!(opts.enable_streaming);
        let sc = opts.streaming_config.unwrap();
        assert_eq!(sc.chunk_size, 5000);
    }

    #[test]
    fn parallel_config_from_flags() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--enable-parallel",
            "--parallel-threads",
            "8",
        ]);
        let opts = execution(&m);
        assert!(opts.enable_parallel);
        let pc = opts.parallel_config.unwrap();
        assert_eq!(pc.max_threads, Some(8));
    }

    #[test]
    fn memory_budget_flags() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--enable-memory-budget",
            "--memory-budget-mb",
            "512",
        ]);
        let opts = execution(&m);
        assert!(opts.enable_memory_budget);
        assert_eq!(opts.memory_budget_mb, Some(512));
    }

    #[test]
    fn invalid_memory_budget_ignored() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--memory-budget-mb",
            "notanumber",
        ]);
        let opts = execution(&m);
        assert_eq!(opts.memory_budget_mb, None);
    }

    #[test]
    fn max_output_rows_flag_propagates_to_runtime_options() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--max-output-rows",
            "2000000",
        ]);
        let opts = execution(&m);
        assert_eq!(opts.max_output_rows, Some(2_000_000));
    }

    #[test]
    fn invalid_max_output_rows_falls_back_to_none() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--max-output-rows",
            "notanumber",
        ]);
        let opts = execution(&m);
        assert_eq!(opts.max_output_rows, None);
    }

    #[test]
    fn invalid_streaming_chunk_size_uses_default() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--streaming-chunk-size",
            "abc",
        ]);
        let opts = execution(&m);
        if let Some(sc) = opts.streaming_config {
            assert_eq!(sc.chunk_size, 10_000);
        }
    }

    #[test]
    fn execution_timestamp_flag_sets_explicit_timestamp() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--execution-timestamp",
            "2026-05-05T00:00:00Z",
        ]);
        let opts = execution(&m);
        assert_eq!(
            opts.execution_timestamp
                .map(|timestamp| timestamp.to_rfc3339()),
            Some("2026-05-05T00:00:00+00:00".to_string())
        );
        assert!(opts.require_explicit_execution_timestamp);
    }

    #[test]
    fn invalid_execution_timestamp_falls_back_to_shell_time() {
        let m = matches_from(&[
            "cli",
            "-p",
            "p.ncl",
            "-i",
            "i.csv",
            "-o",
            "o.csv",
            "--execution-timestamp",
            "not-a-timestamp",
        ]);
        let opts = execution(&m);
        assert!(opts.execution_timestamp.is_some());
        assert!(!opts.require_explicit_execution_timestamp);
    }
}
