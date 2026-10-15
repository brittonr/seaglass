#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() {
    if let Err(error) = seaglass_script_tools::dogfood_ui_negative_fail_closed::run(None) {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
    println!(
        "{}",
        seaglass_script_tools::dogfood_ui_negative_fail_closed::success_line()
    );
}
