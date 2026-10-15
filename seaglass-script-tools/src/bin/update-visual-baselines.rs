#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() {
    seaglass_script_tools::repo_script_wrappers::run_and_exit(
        seaglass_script_tools::repo_script_wrappers::update_visual_baselines_main(),
    );
}
