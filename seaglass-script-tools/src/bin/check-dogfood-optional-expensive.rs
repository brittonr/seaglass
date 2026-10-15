#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    let repo_root = std::env::var("ROOT").unwrap_or_else(|_| ".".to_string());
    assert!(!repo_root.is_empty());
    assert!(std::path::Path::new(&repo_root)
        .components()
        .next()
        .is_some());
    let args = std::env::args().skip(1).collect::<Vec<_>>();

    match seaglass_script_tools::dogfood_optional_expensive::run(
        std::path::Path::new(&repo_root),
        &args,
    ) {
        Ok(seaglass_script_tools::dogfood_optional_expensive::Outcome::SelfTestPassed)
        | Ok(seaglass_script_tools::dogfood_optional_expensive::Outcome::AggregatePassed) => {
            std::process::ExitCode::SUCCESS
        }
        Err(seaglass_script_tools::dogfood_optional_expensive::Error::Usage) => {
            eprintln!(
                "{}",
                seaglass_script_tools::dogfood_optional_expensive::Error::Usage
            );
            std::process::ExitCode::from(64)
        }
        Err(
            error @ (seaglass_script_tools::dogfood_optional_expensive::Error::UnsupportedChildren {
                ..
            }
            | seaglass_script_tools::dogfood_optional_expensive::Error::MissingEvidenceEnv {
                ..
            }),
        ) => {
            eprintln!("{error}");
            std::process::ExitCode::from(127)
        }
        Err(seaglass_script_tools::dogfood_optional_expensive::Error::ChildGateFailed {
            gate,
            status,
        }) => {
            eprintln!("child gate {gate} failed with status {status:?}");
            std::process::ExitCode::from(child_gate_exit_code(status))
        }
        Err(seaglass_script_tools::dogfood_optional_expensive::Error::ChildGateSpawn {
            gate,
            source,
        }) => {
            eprintln!("failed to run child gate {gate}: {source}");
            std::process::ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn child_gate_exit_code(status: Option<i32>) -> u8 {
    let Some(status) = status else {
        return 1;
    };

    match u8::try_from(status) {
        Ok(code) => code,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn child_gate_exit_code_preserves_valid_code() {
        assert_eq!(super::child_gate_exit_code(Some(64)), 64);
        assert_ne!(super::child_gate_exit_code(Some(64)), 1);
    }

    #[test]
    fn child_gate_exit_code_falls_back_for_missing_or_invalid_code() {
        assert_eq!(super::child_gate_exit_code(None), 1);
        assert_eq!(super::child_gate_exit_code(Some(-1)), 1);
        assert_eq!(super::child_gate_exit_code(Some(256)), 1);
    }
}
