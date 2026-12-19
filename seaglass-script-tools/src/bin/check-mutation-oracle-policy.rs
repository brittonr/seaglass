#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

fn main() -> std::process::ExitCode {
    let result = seaglass_script_tools::paths::current_repo_root()
        .map_err(|error| error.to_string())
        .and_then(|root| {
            seaglass_script_tools::mutation_oracle_policy::check(&root)
                .map_err(|error| error.to_string())
        });
    match result {
        Ok(()) => {
            println!("mutation oracle policy generated artifact valid");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
