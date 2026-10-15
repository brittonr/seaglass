#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    match seaglass_script_tools::dogfood_ui_accessibility_keyboard::run(None) {
        Ok(()) => {
            println!(
                "{}",
                seaglass_script_tools::dogfood_ui_accessibility_keyboard::success_line()
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
