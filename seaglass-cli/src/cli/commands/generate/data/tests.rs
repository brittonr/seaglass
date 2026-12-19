const PARSED_ROWS: usize = 3;
const PARSED_SEED: u64 = 9;
const OUTPUT_EXTENSION_ERROR: &str = "generate-data currently supports CSV output paths only";
#[cfg(any(target_os = "linux", target_os = "android"))]
const UNIX_PERMISSION_MASK: u32 = 0o777;
#[cfg(any(target_os = "linux", target_os = "android"))]
const USER_EXPORT_MODE: u32 = 0o644;
#[cfg(any(target_os = "linux", target_os = "android"))]
const ORIGINAL_OUTPUT: &[u8] = b"old";
#[cfg(any(target_os = "linux", target_os = "android"))]
const REPLACEMENT_OUTPUT: &[u8] = b"amount\n10\n";

fn matches(args: &[&str]) -> clap::ArgMatches {
    crate::cli::app::create_cli_app()
        .try_get_matches_from(args)
        .expect("valid args")
        .subcommand_matches("generate-data")
        .expect("generate-data subcommand")
        .clone()
}

#[test]
fn options_require_exactly_one_source() {
    let no_source = matches(&[
        "seaglass-cli",
        "generate-data",
        "--out",
        "target/tmp/out.csv",
    ]);
    assert!(super::extract_options(&no_source).is_err());

    let both = matches(&[
        "seaglass-cli",
        "generate-data",
        "--pipeline",
        "p.json",
        "--schema",
        "s.json",
        "--out",
        "target/tmp/out.csv",
    ]);
    assert!(super::extract_options(&both).is_err());
}

#[test]
fn options_parse_seed_rows_and_mode() {
    let parsed = super::extract_options(&matches(&[
        "seaglass-cli",
        "generate-data",
        "--schema",
        "schema.json",
        "--rows",
        "3",
        "--seed",
        "9",
        "--mode",
        "edge",
        "--out",
        "target/tmp/out.csv",
    ]))
    .expect("options parse");

    assert_eq!(parsed.rows, PARSED_ROWS);
    assert_eq!(parsed.seed, PARSED_SEED);
    assert_eq!(
        parsed.mode,
        seaglass_sample_data_provider::synthetic_data::SyntheticGenerationMode::Edge
    );
}

// r[verify durable-publication.cli-output-publication]
#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn output_writer_publishes_exact_replacement_bytes_with_export_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().expect("temporary directory should exist");
    let path = directory.path().join("out.csv");
    std::fs::write(&path, ORIGINAL_OUTPUT).expect("seed output should write");

    super::write_output(&path, REPLACEMENT_OUTPUT, true).expect("export should publish");

    assert_eq!(
        std::fs::read(&path).expect("export should be readable"),
        REPLACEMENT_OUTPUT
    );
    assert_eq!(
        std::fs::metadata(&path)
            .expect("export metadata should be readable")
            .permissions()
            .mode()
            & UNIX_PERMISSION_MASK,
        USER_EXPORT_MODE
    );
}

#[test]
fn output_writer_rejects_non_csv_paths() {
    let path = std::path::PathBuf::from("target/tmp/synthetic-output-boundary/out.parquet");
    let error = super::write_output(
        &path,
        b"amount
10
",
        true,
    )
    .expect_err("non-CSV output should fail closed");

    assert!(
        error.to_string().contains(OUTPUT_EXTENSION_ERROR),
        "unexpected error: {error}"
    );
}
