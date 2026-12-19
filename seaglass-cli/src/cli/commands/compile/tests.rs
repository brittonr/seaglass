use super::{compile_pipeline_bundle, format_text_report, run_compile, CompileMode, Options};
use crate::cli::commands::compile::bundle::{
    verify_bundle_dir, CompiledBundleManifest, BUNDLE_MANIFEST_FILENAME, CANONICAL_PLAN_ARTIFACT,
    PIPELINE_SOURCE_ARTIFACT,
};

const SAMPLE_PIPELINE_NCL: &str = r#"{
  version = "1.0.0",
  metadata = {
    name = "compile-test",
    description = "Deterministic compile test pipeline",
  },
  io = {
    input_files = ["input.csv"],
    output_file = "output.parquet",
    input_format = "csv",
    output_format = "parquet",
  },
  pipeline = [
    {
      id = "clean",
      name = "Clean",
      transformations = [
        {
          "type" = "Trim",
          column = "name",
        },
      ],
    },
  ],
}
"#;

#[test]
fn compile_produces_deterministic_verifiable_bundle() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let pipeline_path = tmp.path().join("pipeline.ncl");
    std::fs::write(&pipeline_path, SAMPLE_PIPELINE_NCL).expect("write pipeline");

    let out_a = tmp.path().join("bundle-a");
    let out_b = tmp.path().join("bundle-b");
    let manifest_a = compile_pipeline_bundle(&pipeline_path, &out_a, &[], false)
        .expect("first compile should succeed");
    let manifest_b = compile_pipeline_bundle(&pipeline_path, &out_b, &[], false)
        .expect("second compile should succeed");

    assert_eq!(manifest_a, manifest_b);
    assert_eq!(manifest_a.bundle_digest_b3, manifest_b.bundle_digest_b3);
    assert_eq!(manifest_a.requirements.input_format, "csv");
    assert_eq!(manifest_a.requirements.output_format, "parquet");
    assert_eq!(
        manifest_a.requirements.required_connectors,
        vec!["local-file".to_string()]
    );
    assert_eq!(manifest_a.requirements.node_count, 1);
    assert_eq!(
        manifest_a.requirements.transformation_types,
        vec!["Trim".to_string()]
    );

    let report = run_compile(&Options {
        mode: CompileMode::Verify {
            bundle_dir: out_a.clone(),
        },
        is_json: false,
    })
    .expect("verify should succeed");
    assert!(report.verified);
    assert!(format_text_report(&report).contains("Verified Seaglass pipeline bundle"));
}

#[test]
fn verify_fails_closed_on_tampered_artifact_or_manifest() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let pipeline_path = tmp.path().join("pipeline.ncl");
    std::fs::write(&pipeline_path, SAMPLE_PIPELINE_NCL).expect("write pipeline");

    let out = tmp.path().join("bundle");
    compile_pipeline_bundle(&pipeline_path, &out, &[], false).expect("compile");

    // Tamper pipeline.ncl
    let source_path = out.join(PIPELINE_SOURCE_ARTIFACT);
    let orig_source = std::fs::read(&source_path).expect("read source");
    std::fs::write(&source_path, b"// tampered\n").expect("tamper source");
    assert!(verify_bundle_dir(&out).is_err());
    std::fs::write(&source_path, &orig_source).expect("restore source");
    assert!(verify_bundle_dir(&out).is_ok());

    // Tamper plan.canonical.json
    let plan_path = out.join(CANONICAL_PLAN_ARTIFACT);
    let orig_plan = std::fs::read(&plan_path).expect("read plan");
    std::fs::write(&plan_path, b"{}").expect("tamper plan");
    assert!(verify_bundle_dir(&out).is_err());
    std::fs::write(&plan_path, &orig_plan).expect("restore plan");
    assert!(verify_bundle_dir(&out).is_ok());

    // Tamper manifest requirements without updating bundle_digest_b3
    let manifest_path = out.join(BUNDLE_MANIFEST_FILENAME);
    let mut manifest: CompiledBundleManifest =
        serde_json::from_slice(&std::fs::read(&manifest_path).expect("read manifest"))
            .expect("decode manifest");
    manifest.requirements.node_count = 99;
    std::fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).expect("encode manifest"),
    )
    .expect("write tampered manifest");
    assert!(verify_bundle_dir(&out).is_err());
}

#[test]
fn verify_fails_closed_on_missing_file_and_path_traversal() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let pipeline_path = tmp.path().join("pipeline.ncl");
    std::fs::write(&pipeline_path, SAMPLE_PIPELINE_NCL).expect("write pipeline");

    let out = tmp.path().join("bundle");
    compile_pipeline_bundle(&pipeline_path, &out, &[], false).expect("compile");

    // Path traversal inside manifest.json
    let manifest_path = out.join(BUNDLE_MANIFEST_FILENAME);
    let mut manifest: CompiledBundleManifest =
        serde_json::from_slice(&std::fs::read(&manifest_path).expect("read manifest"))
            .expect("decode manifest");
    manifest.artifacts[0].relative_path = "../escape.ncl".to_string();
    std::fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).expect("encode manifest"),
    )
    .expect("write traversal manifest");
    let err = verify_bundle_dir(&out).expect_err("path traversal must fail closed");
    assert!(err.to_string().contains("traversal"));

    // Missing artifact
    let out_missing = tmp.path().join("bundle-missing");
    compile_pipeline_bundle(&pipeline_path, &out_missing, &[], false).expect("compile");
    std::fs::remove_file(out_missing.join(CANONICAL_PLAN_ARTIFACT)).expect("delete plan");
    assert!(verify_bundle_dir(&out_missing).is_err());
}

#[cfg(unix)]
#[test]
fn verify_fails_closed_on_symlink_artifact() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let pipeline_path = tmp.path().join("pipeline.ncl");
    std::fs::write(&pipeline_path, SAMPLE_PIPELINE_NCL).expect("write pipeline");

    let out = tmp.path().join("bundle");
    compile_pipeline_bundle(&pipeline_path, &out, &[], false).expect("compile");

    let target_copy = tmp.path().join("outside.ncl");
    let bundled = out.join(PIPELINE_SOURCE_ARTIFACT);
    std::fs::copy(&bundled, &target_copy).expect("copy");
    std::fs::remove_file(&bundled).expect("remove regular file");
    std::os::unix::fs::symlink(&target_copy, &bundled).expect("create symlink");

    let err = verify_bundle_dir(&out).expect_err("symlink artifact must fail closed");
    assert!(err.to_string().contains("symlink"));
}
