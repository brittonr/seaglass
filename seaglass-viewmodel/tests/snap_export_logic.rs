#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use insta::assert_debug_snapshot;
use seaglass_viewmodel::display::export_logic::*;

// ---------- export_filename ----------

#[test]
fn export_filenames() {
    let cases = [
        ("simple", "CSV Import", "csv"),
        ("with_spaces", "My Data Source", "parquet"),
        ("uppercase", "SALES DATA", "json"),
        ("mixed", "Customer Orders v2", "xml"),
    ];

    for (name, node_name, ext) in &cases {
        let result = export_filename(ExportFilenameRequest {
            node_name,
            extension: ext,
        });
        assert_debug_snapshot!(format!("filename_{name}"), result);
    }
}
