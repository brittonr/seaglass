#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    let repo_root = match std::env::var_os("ROOT") {
        Some(root) => std::path::PathBuf::from(root),
        None => match seaglass_script_tools::paths::current_repo_root() {
            Ok(root) => root,
            Err(error) => {
                eprintln!("error: {error}");
                return std::process::ExitCode::from(1);
            }
        },
    };
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert!(args.len() < 128);
    assert_eq!(args.iter().filter(|arg| arg.is_empty()).count(), 0);

    match seaglass_script_tools::dogfood_readiness_profile::run(&repo_root, &args) {
        Ok(seaglass_script_tools::dogfood_readiness_profile::Outcome::Listed(lines)) => {
            for line in lines {
                println!("{line}");
            }
            std::process::ExitCode::SUCCESS
        }
        Ok(seaglass_script_tools::dogfood_readiness_profile::Outcome::Supported {
            name,
            status,
        }) => {
            println!("readiness promotion profile ok: {name} ({status})");
            std::process::ExitCode::SUCCESS
        }
        Ok(seaglass_script_tools::dogfood_readiness_profile::Outcome::BlockedUntilEvidence {
            name,
        }) => {
            eprintln!(
                "readiness promotion profile blocked until executable evidence exists: {name}"
            );
            std::process::ExitCode::from(127)
        }
        Ok(seaglass_script_tools::dogfood_readiness_profile::Outcome::UnsupportedFailClosed {
            name,
        }) => {
            eprintln!("readiness promotion profile unsupported/fail-closed: {name}");
            std::process::ExitCode::from(127)
        }
        Err(seaglass_script_tools::dogfood_readiness_profile::Error::Usage) => {
            eprintln!(
                "usage: scripts/check-dogfood-readiness-profile.sh [--profile NAME] [--list]"
            );
            std::process::ExitCode::from(64)
        }
        Err(seaglass_script_tools::dogfood_readiness_profile::Error::GateFailed {
            source:
                seaglass_script_tools::command::Error::Failed {
                    status: Some(status),
                    stdout,
                    stderr,
                    ..
                },
        }) => {
            print!("{stdout}");
            eprint!("{stderr}");
            std::process::ExitCode::from(gate_exit_code(status))
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(1)
        }
    }
}

fn gate_exit_code(status: i32) -> u8 {
    match u8::try_from(status) {
        Ok(code) => code,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn gate_exit_code_preserves_valid_code() {
        assert_eq!(super::gate_exit_code(64), 64);
        assert_ne!(super::gate_exit_code(64), 1);
    }

    #[test]
    fn gate_exit_code_falls_back_for_invalid_code() {
        assert_eq!(super::gate_exit_code(-1), 1);
        assert_eq!(super::gate_exit_code(256), 1);
    }
}
