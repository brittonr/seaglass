#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let options = match seaglass_script_tools::dogfood_release_readiness::parse_args(&args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(64);
        }
    };
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());
    match seaglass_script_tools::dogfood_release_readiness::run(&repo_root, &options) {
        Ok(outcome) => match outcome.status {
            seaglass_script_tools::dogfood_release_readiness::Status::Pass => {}
            seaglass_script_tools::dogfood_release_readiness::Status::Fail => {
                std::process::exit(1);
            }
            seaglass_script_tools::dogfood_release_readiness::Status::Blocked => {
                std::process::exit(2);
            }
        },
        Err(
            error @ (seaglass_script_tools::dogfood_release_readiness::Error::Usage
            | seaglass_script_tools::dogfood_release_readiness::Error::MissingValue {
                ..
            }),
        ) => {
            eprintln!("{error}");
            std::process::exit(64);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
