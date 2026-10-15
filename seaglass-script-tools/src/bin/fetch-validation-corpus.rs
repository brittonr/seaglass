#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Materialize and verify the pinned real-world validation corpus slices.

use seaglass_content_identity::{fingerprint_canonical_bytes, FingerprintDomain};
use seaglass_script_tools::paths;

const FAILURE_EXIT_CODE: u8 = 1;
const HELP_FLAG: &str = "--help";
const HELP_SHORT_FLAG: &str = "-h";
const VERIFY_ONLY_FLAG: &str = "--verify-only";
const PRINT_DIGESTS_FLAG: &str = "--print-digests";
const CACHE_FLAG: &str = "--cache";
const USAGE: &str =
    "usage: fetch-validation-corpus [--verify-only] [--print-digests] [--cache DIR]";

const MANIFEST_PATH: &str = "docs/fixtures/validation-corpus/manifest.ncl";
const DEFAULT_CACHE_PATH: &str = "target/benchmark-data/validation-corpus";
const MANIFEST_SCHEMA: &str = "seaglass.validation-corpus-manifest.v1";
const PINNED_CONVERTER: &str = "polars==1.32.0";
const BLAKE3_ALGORITHM: &str = "blake3-256";
const RAW_BYTES_CANONICALIZATION: &str = "seaglass.raw-bytes.v2";
const HASH_HEX_LENGTH: usize = 64;
const EXPECTED_SOURCE_COUNT: usize = 2;
const EXPECTED_SLICE_COUNT: usize = 3;
const MAX_SOURCE_COUNT: usize = 8;
const MAX_SLICE_COUNT: usize = 16;

const FLIGHTS_SOURCE_ID: &str = "bts-flights-weather-2020";
const DEFECT_SLICE_ID: &str = "flights-weather-defects";
const CLEAN_SLICE_ID: &str = "flights-weather-clean";
const DOWNLOAD_MATERIALIZER: &str = "download";
const POLARS_SLICE_MATERIALIZER: &str = "polars-slice";
const DEFECT_MISSING_ROW_LIMIT: &str = "48";
const DEFECT_TIME_ROW_LIMIT: &str = "16";
const CLEAN_ROW_LIMIT: &str = "64";

const CURL_TOOL: &str = "curl";
const CURL_RETRY_COUNT: &str = "3";
const CURL_RETRY_DELAY_SECONDS: &str = "2";
const CURL_CONNECT_TIMEOUT_SECONDS: &str = "30";
const CURL_MAX_TIME_SECONDS: &str = "900";
const PARTIAL_EXTENSION: &str = "part";

const CONVERTER_TOOL: &str = "uv";
const CONVERTER_PROGRAM: &str = r#"
import pathlib, sys
import polars as pl
source, defects_path, clean_path = sys.argv[1:4]
missing_limit, time_limit, clean_limit = map(int, sys.argv[4:7])
columns = [
    "operating_carrier", "flight_number", "origin_iata", "dest_iata",
    "sched_dep_utc", "actual_dep_utc", "wx_origin_temp_c",
    "wx_origin_obs_missing", "time_identity_violation",
]
order = ["sched_dep_utc", "flight_number", "origin_iata"]
source_frame = pl.scan_parquet(source).select(columns)
missing = source_frame.filter(
    pl.col("wx_origin_obs_missing") | pl.col("actual_dep_utc").is_null()
).sort(order).head(missing_limit)
time_bad = source_frame.filter(pl.col("time_identity_violation")).sort(order).head(time_limit)
defects = pl.concat([missing, time_bad]).unique().sort(order).collect()
clean = source_frame.filter(
    ~pl.col("wx_origin_obs_missing")
    & ~pl.col("time_identity_violation")
    & pl.col("actual_dep_utc").is_not_null()
    & pl.col("operating_carrier").str.contains(r"^[A-Z0-9]{2}$")
    & pl.col("origin_iata").str.contains(r"^[A-Z]{3}$")
    & pl.col("dest_iata").str.contains(r"^[A-Z]{3}$")
).sort(order).head(clean_limit).collect()
pathlib.Path(defects_path).parent.mkdir(parents=True, exist_ok=True)
defects.write_parquet(defects_path, compression="snappy")
clean.write_parquet(clean_path, compression="snappy")
"#;

#[derive(Debug, Clone, serde::Deserialize)]
struct Manifest {
    schema: String,
    converter: String,
    sources: Vec<Source>,
    slices: Vec<Slice>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct Source {
    id: String,
    revision: String,
    url: String,
    license: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct Slice {
    id: String,
    source_id: String,
    path: String,
    role: String,
    materializer: String,
    rows: u64,
    columns: Vec<String>,
    selection: String,
    bytes: u64,
    algorithm: String,
    canonicalization: String,
    digest: String,
}

#[derive(Debug, Default)]
struct Options {
    verify_only: bool,
    print_digests: bool,
    cache: Option<std::path::PathBuf>,
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("validation-corpus error: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args
        .iter()
        .any(|arg| arg == HELP_FLAG || arg == HELP_SHORT_FLAG)
    {
        println!("{USAGE}");
        return Ok(());
    }
    let options = parse_options(&args)?;
    let root = paths::current_repo_root()?;
    let manifest_path = root.join(MANIFEST_PATH);
    let manifest: Manifest = seaglass_nickel_eval::evaluate_file(&manifest_path)?;
    validate_manifest(&manifest)?;
    let cache = options
        .cache
        .unwrap_or_else(|| root.join(DEFAULT_CACHE_PATH));

    if !options.verify_only && !options.print_digests {
        materialize_missing(&manifest, &cache)?;
    }
    if options.print_digests {
        print_digests(&manifest, &cache)?;
        return Ok(());
    }
    verify_all(&manifest, &cache)?;
    Ok(())
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            VERIFY_ONLY_FLAG => options.verify_only = true,
            PRINT_DIGESTS_FLAG => options.print_digests = true,
            CACHE_FLAG => {
                index = index.checked_add(1).ok_or("argument index overflow")?;
                let value = args.get(index).ok_or("--cache requires a directory")?;
                options.cache = Some(std::path::PathBuf::from(value));
            }
            other => return Err(format!("unknown argument `{other}`; {USAGE}")),
        }
        index = index.checked_add(1).ok_or("argument index overflow")?;
    }
    Ok(options)
}

fn validate_manifest(manifest: &Manifest) -> Result<(), String> {
    if manifest.schema != MANIFEST_SCHEMA {
        return Err(format!("unsupported manifest schema `{}`", manifest.schema));
    }
    if manifest.converter != PINNED_CONVERTER {
        return Err(format!("converter must be pinned to `{PINNED_CONVERTER}`"));
    }
    if manifest.sources.len() != EXPECTED_SOURCE_COUNT || manifest.sources.len() > MAX_SOURCE_COUNT
    {
        return Err("manifest must contain exactly the reviewed source set".to_string());
    }
    if manifest.slices.len() != EXPECTED_SLICE_COUNT || manifest.slices.len() > MAX_SLICE_COUNT {
        return Err("manifest must contain exactly the reviewed slice set".to_string());
    }
    validate_sources(&manifest.sources)?;
    validate_slices(manifest)
}

fn validate_sources(sources: &[Source]) -> Result<(), String> {
    let mut ids = std::collections::HashSet::with_capacity(sources.len());
    for source in sources {
        if !ids.insert(source.id.as_str()) {
            return Err(format!("duplicate source id `{}`", source.id));
        }
        if source.revision.is_empty()
            || source.license.is_empty()
            || !source.url.starts_with("https://")
        {
            return Err(format!(
                "source `{}` has incomplete pinned provenance",
                source.id
            ));
        }
    }
    Ok(())
}

fn validate_slices(manifest: &Manifest) -> Result<(), String> {
    let source_ids = manifest
        .sources
        .iter()
        .map(|source| source.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let mut slice_ids = std::collections::HashSet::with_capacity(manifest.slices.len());
    for slice in &manifest.slices {
        if !slice_ids.insert(slice.id.as_str()) {
            return Err(format!("duplicate slice id `{}`", slice.id));
        }
        if !source_ids.contains(slice.source_id.as_str()) {
            return Err(format!("slice `{}` references an unknown source", slice.id));
        }
        validate_slice(slice)?;
    }
    Ok(())
}

fn validate_slice(slice: &Slice) -> Result<(), String> {
    let path = std::path::Path::new(&slice.path);
    let is_safe_path = !path.is_absolute()
        && path.components().all(|component| {
            matches!(
                component,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        });
    if !is_safe_path {
        return Err(format!("slice `{}` has an unsafe cache path", slice.id));
    }
    if slice.rows == 0 || slice.bytes == 0 || slice.columns.is_empty() {
        return Err(format!("slice `{}` has an empty bound or shape", slice.id));
    }
    if slice.role.is_empty() || slice.selection.is_empty() {
        return Err(format!(
            "slice `{}` lacks role or selection provenance",
            slice.id
        ));
    }
    if !matches!(
        slice.materializer.as_str(),
        DOWNLOAD_MATERIALIZER | POLARS_SLICE_MATERIALIZER
    ) {
        return Err(format!(
            "slice `{}` has an unsupported materializer",
            slice.id
        ));
    }
    if slice.algorithm != BLAKE3_ALGORITHM
        || slice.canonicalization != RAW_BYTES_CANONICALIZATION
        || slice.digest.len() != HASH_HEX_LENGTH
        || !slice
            .digest
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err(format!(
            "slice `{}` has an invalid BLAKE3 identity",
            slice.id
        ));
    }
    Ok(())
}

fn materialize_missing(
    manifest: &Manifest,
    cache: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    for slice in &manifest.slices {
        let destination = cache.join(&slice.path);
        if slice.materializer == DOWNLOAD_MATERIALIZER && !destination.exists() {
            let source = source_by_id(manifest, &slice.source_id)?;
            download(&source.url, &destination)?;
        }
    }
    let defects = slice_by_id(manifest, DEFECT_SLICE_ID)?;
    let clean = slice_by_id(manifest, CLEAN_SLICE_ID)?;
    if !cache.join(&defects.path).exists() || !cache.join(&clean.path).exists() {
        let source = source_by_id(manifest, FLIGHTS_SOURCE_ID)?;
        materialize_flights(
            &source.url,
            cache.join(&defects.path),
            cache.join(&clean.path),
        )?;
    }
    Ok(())
}

fn source_by_id<'a>(manifest: &'a Manifest, id: &str) -> Result<&'a Source, String> {
    manifest
        .sources
        .iter()
        .find(|source| source.id == id)
        .ok_or_else(|| format!("source `{id}` is missing"))
}

fn slice_by_id<'a>(manifest: &'a Manifest, id: &str) -> Result<&'a Slice, String> {
    manifest
        .slices
        .iter()
        .find(|slice| slice.id == id)
        .ok_or_else(|| format!("slice `{id}` is missing"))
}

fn download(url: &str, destination: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = destination.with_extension(PARTIAL_EXTENSION);
    let status = std::process::Command::new(CURL_TOOL)
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--retry",
            CURL_RETRY_COUNT,
            "--retry-delay",
            CURL_RETRY_DELAY_SECONDS,
            "--connect-timeout",
            CURL_CONNECT_TIMEOUT_SECONDS,
            "--max-time",
            CURL_MAX_TIME_SECONDS,
            "-o",
        ])
        .arg(&partial)
        .arg(url)
        .status()?;
    if !status.success() {
        return Err(format!("download command failed for pinned source `{url}`").into());
    }
    std::fs::rename(partial, destination)?;
    Ok(())
}

fn materialize_flights(
    source: &str,
    defects: std::path::PathBuf,
    clean: std::path::PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = defects.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let defects_partial = defects.with_extension(PARTIAL_EXTENSION);
    let clean_partial = clean.with_extension(PARTIAL_EXTENSION);
    let status = std::process::Command::new(CONVERTER_TOOL)
        .args([
            "run",
            "--quiet",
            "--with",
            PINNED_CONVERTER,
            "python",
            "-c",
            CONVERTER_PROGRAM,
            source,
        ])
        .arg(&defects_partial)
        .arg(&clean_partial)
        .args([
            DEFECT_MISSING_ROW_LIMIT,
            DEFECT_TIME_ROW_LIMIT,
            CLEAN_ROW_LIMIT,
        ])
        .status()?;
    if !status.success() {
        return Err("pinned Polars corpus slice conversion failed".into());
    }
    std::fs::rename(defects_partial, defects)?;
    std::fs::rename(clean_partial, clean)?;
    Ok(())
}

fn hash_file(
    path: &std::path::Path,
) -> Result<(u64, seaglass_content_identity::DomainSeparatedFingerprint), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let size = u64::try_from(bytes.len()).map_err(|error| format!("size conversion: {error}"))?;
    Ok((
        size,
        fingerprint_canonical_bytes(FingerprintDomain::Artifact, &bytes),
    ))
}

fn verify_all(manifest: &Manifest, cache: &std::path::Path) -> Result<(), String> {
    let mut failures = Vec::with_capacity(manifest.slices.len());
    for slice in &manifest.slices {
        let path = cache.join(&slice.path);
        match verify_slice(slice, &path) {
            Ok(()) => println!("validation-corpus verified {} {}", slice.id, path.display()),
            Err(error) => failures.push(format!("{}: {error}", slice.id)),
        }
    }
    if failures.is_empty() {
        println!(
            "validation-corpus verified {} pinned slices",
            manifest.slices.len()
        );
        return Ok(());
    }
    Err(failures.join("\n"))
}

fn verify_slice(slice: &Slice, path: &std::path::Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("missing slice at {}", path.display()));
    }
    let (bytes, fingerprint) = hash_file(path)?;
    if bytes != slice.bytes {
        return Err(format!("byte size {bytes} != expected {}", slice.bytes));
    }
    if fingerprint.algorithm != slice.algorithm
        || fingerprint.canonicalization != slice.canonicalization
        || fingerprint.digest != slice.digest
    {
        return Err("BLAKE3 identity mismatch".to_string());
    }
    Ok(())
}

fn print_digests(manifest: &Manifest, cache: &std::path::Path) -> Result<(), String> {
    for slice in &manifest.slices {
        let path = cache.join(&slice.path);
        let (bytes, fingerprint) = hash_file(&path)?;
        println!(
            "{} bytes={} algorithm={} canonicalization={} digest={}",
            slice.id,
            bytes,
            fingerprint.algorithm,
            fingerprint.canonicalization,
            fingerprint.digest
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_manifest() -> Manifest {
        Manifest {
            schema: MANIFEST_SCHEMA.to_string(),
            converter: PINNED_CONVERTER.to_string(),
            sources: vec![
                Source {
                    id: FLIGHTS_SOURCE_ID.to_string(),
                    revision: "revision-a".to_string(),
                    url: "https://example.invalid/flights.parquet".to_string(),
                    license: "CC-BY-4.0".to_string(),
                },
                Source {
                    id: "measurements".to_string(),
                    revision: "revision-b".to_string(),
                    url: "https://example.invalid/measurements.txt".to_string(),
                    license: "Apache-2.0".to_string(),
                },
            ],
            slices: vec![
                slice(
                    DEFECT_SLICE_ID,
                    FLIGHTS_SOURCE_ID,
                    POLARS_SLICE_MATERIALIZER,
                ),
                slice(CLEAN_SLICE_ID, FLIGHTS_SOURCE_ID, POLARS_SLICE_MATERIALIZER),
                slice("measurements", "measurements", DOWNLOAD_MATERIALIZER),
            ],
        }
    }

    fn slice(id: &str, source_id: &str, materializer: &str) -> Slice {
        Slice {
            id: id.to_string(),
            source_id: source_id.to_string(),
            path: format!("{id}.fixture"),
            role: "fixture".to_string(),
            materializer: materializer.to_string(),
            rows: 1,
            columns: vec!["column".to_string()],
            selection: "bounded".to_string(),
            bytes: 1,
            algorithm: BLAKE3_ALGORITHM.to_string(),
            canonicalization: RAW_BYTES_CANONICALIZATION.to_string(),
            digest: "a".repeat(HASH_HEX_LENGTH),
        }
    }

    #[test]
    fn reviewed_manifest_shape_is_accepted() {
        let manifest = valid_manifest();
        assert!(validate_manifest(&manifest).is_ok());
        assert_eq!(manifest.sources.len(), EXPECTED_SOURCE_COUNT);
        assert_eq!(manifest.slices.len(), EXPECTED_SLICE_COUNT);
    }

    #[test]
    fn unsafe_slice_path_is_rejected() {
        let mut manifest = valid_manifest();
        manifest.slices[0].path = "../escape".to_string();
        let result = validate_manifest(&manifest);
        assert!(result.is_err());
        assert!(result
            .err()
            .is_some_and(|error| error.contains("unsafe cache path")));
    }

    #[test]
    fn unknown_source_reference_is_rejected() {
        let mut manifest = valid_manifest();
        manifest.slices[0].source_id = "unknown".to_string();
        let result = validate_manifest(&manifest);
        assert!(result.is_err());
        assert!(result
            .err()
            .is_some_and(|error| error.contains("unknown source")));
    }
}
