fn main() -> std::process::ExitCode {
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let root = match std::env::var_os("ROOT") {
            Some(root) => std::path::PathBuf::from(root),
            None => seaglass_script_tools::paths::current_repo_root()?,
        };
        let report = seaglass_script_tools::synthetic::owner::boundary::check(&root)?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        Ok(())
    })();
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("synthetic data owner boundary check failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}
