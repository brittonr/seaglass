#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_script_tools::connector_script_checks::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(error) = check_http_webhook_promotion_evidence(&args) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
