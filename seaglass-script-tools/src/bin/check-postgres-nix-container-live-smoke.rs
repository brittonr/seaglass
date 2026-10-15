#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() {
    if let Err(error) =
        seaglass_script_tools::postgres_nix_container_live_smoke::run(std::env::args().skip(1))
    {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
