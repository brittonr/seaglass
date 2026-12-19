#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("rustfmt ratchet could not locate the repository: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let regressed =
        match seaglass_script_tools::rustfmt_ratchet::staged_modified_rust_paths(&repo_root)
            .and_then(|paths| {
                seaglass_script_tools::rustfmt_ratchet::regressed_paths(&repo_root, &paths)
            }) {
            Ok(regressed) => regressed,
            Err(error) => {
                eprintln!("rustfmt ratchet failed: {error}");
                return std::process::ExitCode::FAILURE;
            }
        };
    if regressed.is_empty() {
        println!("rustfmt ratchet: PASS");
        return std::process::ExitCode::SUCCESS;
    }
    for path in &regressed {
        eprintln!("{path}: rustfmt-clean at HEAD but not as staged; run `rustfmt {path}`");
    }
    eprintln!("rustfmt ratchet: FAIL ({} file(s))", regressed.len());
    std::process::ExitCode::FAILURE
}
