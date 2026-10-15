#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const FAILURE_EXIT_CODE: u8 = 1;
const MAX_POSITIONAL_ARGS: usize = 1;
const USAGE: &str = "usage: profile-harness-timing [TIMINGS_JSONL]";

fn main() -> std::process::ExitCode {
    match run(std::env::args_os().skip(1)) {
        Ok(report) => {
            println!("{report}");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("profile-harness-timing failed: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run(args: impl IntoIterator<Item = std::ffi::OsString>) -> Result<String, Error> {
    let timing_path = timing_path_from_args(args)?;
    let contents =
        std::fs::read_to_string(&timing_path).map_err(|source| Error::ReadTimingFile {
            path: timing_path.clone(),
            source,
        })?;
    seaglass_script_tools::test::harness::timing::profiler::render_timing_report_from_jsonl(
        &contents,
        seaglass_script_tools::test::harness::timing::profiler::ReportOptions {
            hotspot_limit:
                seaglass_script_tools::test::harness::timing::profiler::DEFAULT_REPORT_HOTSPOT_LIMIT,
        },
    )
    .map_err(Error::Profile)
}

fn timing_path_from_args(
    args: impl IntoIterator<Item = std::ffi::OsString>,
) -> Result<std::path::PathBuf, Error> {
    let args = args.into_iter().collect::<Vec<_>>();
    if args.len() > MAX_POSITIONAL_ARGS {
        return Err(Error::Usage(USAGE));
    }

    Ok(args
        .first()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(
                seaglass_script_tools::test::harness::timing::profiler::DEFAULT_TIMING_JSONL,
            )
        }))
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("{0}")]
    Usage(&'static str),
    #[error("failed to read {path}: {source}")]
    ReadTimingFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("{0}")]
    Profile(seaglass_script_tools::test::harness::timing::profiler::TimingProfilerError),
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_ELAPSED_MS: u128 = 10;
    const SECOND_ELAPSED_MS: u128 = 20;
    const TOO_MANY_ARG_COUNT: usize = 2;

    #[test]
    fn defaults_to_standard_timing_jsonl_path() {
        let path = timing_path_from_args(Vec::<std::ffi::OsString>::new()).expect("default path");

        assert_eq!(
            path,
            std::path::PathBuf::from(
                seaglass_script_tools::test::harness::timing::profiler::DEFAULT_TIMING_JSONL
            )
        );
    }

    #[test]
    fn accepts_explicit_timing_jsonl_path() {
        let path = timing_path_from_args([std::ffi::OsString::from("custom/timings.jsonl")])
            .expect("explicit path");

        assert_eq!(path, std::path::PathBuf::from("custom/timings.jsonl"));
    }

    #[test]
    fn rejects_extra_positional_arguments() {
        let args = std::iter::repeat_with(|| std::ffi::OsString::from("timings.jsonl"))
            .take(TOO_MANY_ARG_COUNT);

        let error = timing_path_from_args(args).expect_err("extra args fail");

        assert!(matches!(error, Error::Usage(USAGE)));
    }

    #[test]
    fn renders_report_from_file_contents() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = temp.path().join("timings.jsonl");
        let contents = format!(
            "{{\"schema_version\":1,\"test_name\":\"first\",\"span_kind\":\"wait\",\"operation\":\"wait_for_text\",\"outcome\":\"success\",\"elapsed_ms\":{FIRST_ELAPSED_MS}}}\n{{\"schema_version\":1,\"test_name\":\"second\",\"span_kind\":\"action\",\"operation\":\"click_by_test_id\",\"target\":\"apply\",\"outcome\":\"success\",\"elapsed_ms\":{SECOND_ELAPSED_MS}}}"
        );
        std::fs::write(&path, contents).expect("write fixture");

        let report = run([path.into_os_string()]).expect("report");

        assert!(report.contains("timing hotspots"));
        assert!(report.contains("click_by_test_id"));
    }
}
