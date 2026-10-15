#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("css asset check failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let repo_root = seaglass_script_tools::paths::current_repo_root()?;
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());
    let check_result = seaglass_script_tools::css::assets::check(&repo_root)?;

    let rendered = seaglass_script_tools::css::assets::render(&check_result);
    for line in &rendered.lines {
        println!("{line}");
    }

    if rendered.is_success {
        Ok(())
    } else {
        Err("CSS asset references are incomplete".into())
    }
}
