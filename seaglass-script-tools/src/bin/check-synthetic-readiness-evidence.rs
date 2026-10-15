fn main() -> std::process::ExitCode {
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let root = match std::env::var_os("ROOT") {
            Some(root) => std::path::PathBuf::from(root),
            None => seaglass_script_tools::paths::current_repo_root()?,
        };
        let out_dir = match std::env::var_os("OUT_DIR") {
            Some(out_dir) => std::path::PathBuf::from(out_dir),
            None => seaglass_script_tools::synthetic::readiness::evidence::default_out_dir(&root),
        };
        let report = seaglass_script_tools::synthetic::readiness::evidence::check(&root, &out_dir)?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        Ok(())
    })();
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("synthetic readiness evidence check failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}
