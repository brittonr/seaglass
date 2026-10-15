#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() {
    let should_write =
        match seaglass_script_tools::checked_view::parse_write_mode(std::env::args().skip(1)) {
            Ok(should_write) => should_write,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        };
    let repo_root = seaglass_script_tools::connector_script_checks::repo_root();
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!std::path::Path::new("docs/connector-readiness-matrix.md")
        .as_os_str()
        .is_empty());

    let result = if should_write {
        seaglass_script_tools::connector_readiness_matrix_sections::write(&repo_root).and_then(
            |()| seaglass_script_tools::connector_script_checks::check_connector_readiness_matrix(),
        )
    } else {
        seaglass_script_tools::connector_script_checks::check_connector_readiness_matrix()
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
