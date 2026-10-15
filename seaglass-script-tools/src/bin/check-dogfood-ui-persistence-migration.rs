#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() {
    if let Err(error) = seaglass_script_tools::dogfood_ui_persistence_migration::run(None) {
        eprintln!("{error}");
        std::process::exit(1);
    }
    println!(
        "{}",
        seaglass_script_tools::dogfood_ui_persistence_migration::success_line()
    );
}
