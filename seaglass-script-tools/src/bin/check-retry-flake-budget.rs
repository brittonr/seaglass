#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const FAILURE_EXIT: u8 = 1;

fn main() -> std::process::ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let request = match seaglass_script_tools::retry::flake::budget::parse_args(&args) {
        Ok(request) => request,
        Err(seaglass_script_tools::retry::flake::budget::Error::Help) => {
            println!("{}", seaglass_script_tools::retry::flake::budget::USAGE);
            return std::process::ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(FAILURE_EXIT);
        }
    };

    let result = match seaglass_script_tools::retry::flake::budget::run_request(&request) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(FAILURE_EXIT);
        }
    };
    print!("{}", result.rendered);
    if result.gate_pass() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::from(FAILURE_EXIT)
    }
}
