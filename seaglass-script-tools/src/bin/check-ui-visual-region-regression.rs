#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const FAILURE_EXIT_CODE: i32 = 1;

fn main() {
    if let Err(error) = seaglass_script_tools::ui::visual::region::regression::run(None) {
        eprintln!("{error}");
        std::process::exit(FAILURE_EXIT_CODE);
    }
    println!(
        "{}",
        seaglass_script_tools::ui::visual::region::regression::success_line()
    );
}
