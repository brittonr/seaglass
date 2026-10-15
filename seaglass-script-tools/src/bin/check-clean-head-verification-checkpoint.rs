#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const CURRENT_HEAD_FLAG: &str = "--current-head";
const USAGE: &str =
    "usage: check-clean-head-verification-checkpoint [--current-head] <checkpoint.md>";

fn main() {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    debug_assert!(args.len() <= 2);
    debug_assert!(!CURRENT_HEAD_FLAG.is_empty());

    let (current_head, checkpoint_path) = match args.as_slice() {
        [checkpoint_path] => (false, checkpoint_path),
        [flag, checkpoint_path] if flag == CURRENT_HEAD_FLAG => (true, checkpoint_path),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };

    let repo_root = std::path::PathBuf::from(".");
    let checkpoint = std::path::PathBuf::from(checkpoint_path);
    let result = if current_head {
        seaglass_script_tools::clean_head_verification_checkpoint::run_current(
            &repo_root,
            &checkpoint,
        )
    } else {
        seaglass_script_tools::clean_head_verification_checkpoint::run_check(
            &repo_root,
            &checkpoint,
        )
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
