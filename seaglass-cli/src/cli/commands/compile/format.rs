//! Human-readable renderer for `seaglass-cli compile` reports.

/// Render a human-readable summary of a compile or verify run.
pub fn text_report(report: &super::CompileCommandReport) -> String {
    debug_assert_ne!(report.bundle_digest_b3, "");
    debug_assert_ne!(report.action, "");
    let mut out = String::new();
    let label = if report.action == "verify" {
        "Verified"
    } else {
        "Compiled"
    };
    out.push_str(&format!(
        "[OK] {label} Seaglass pipeline bundle: {}\n",
        report.bundle_dir
    ));
    out.push_str(&format!(
        "  bundle_digest_b3 : {}\n",
        report.bundle_digest_b3
    ));
    out.push_str(&format!(
        "  formats          : {} -> {}\n",
        report.manifest.requirements.input_format, report.manifest.requirements.output_format
    ));
    out.push_str(&format!(
        "  connectors       : {}\n",
        report.manifest.requirements.required_connectors.join(", ")
    ));
    out.push_str(&format!(
        "  nodes/rules      : {} node(s), {} validation rule(s)\n",
        report.manifest.requirements.node_count, report.manifest.requirements.validation_rule_count
    ));
    for artifact in &report.manifest.artifacts {
        out.push_str(&format!(
            "  artifact         : {} ({} bytes, b3:{})\n",
            artifact.relative_path,
            artifact.size_bytes,
            &artifact.blake3[..16.min(artifact.blake3.len())]
        ));
    }
    out
}
