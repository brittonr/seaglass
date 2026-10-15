use super::*;

pub(super) fn start_http_server(
    repo: &std::path::Path,
    config: &ServeAppConfig,
) -> Result<std::process::Child> {
    debug_assert!(!repo.as_os_str().is_empty());
    debug_assert!(!config.serve_endpoint_text.is_empty());

    println!(
        "Starting http-server on port {}...",
        config.serve_endpoint_text
    );
    let http = std::process::Command::new("npx")
        .current_dir(repo)
        .args([
            "-y",
            "http-server",
            config.build_dir.to_str().unwrap_or(""),
            "-p",
            &config.serve_endpoint_text,
            "-c-1",
            "--silent",
        ])
        .stdout(std::process::Stdio::null())
        .spawn()?;
    wait_for_url(
        &format!("http://localhost:{}/", config.serve_endpoint_text),
        15,
    )?;
    println!("  http://localhost:{}/ ready", config.serve_endpoint_text);
    Ok(http)
}


pub(super) fn print_banner(serve_endpoint_text: &str) {
    println!(
        "\n════════════════════════════════════\n  App:  http://localhost:{serve_endpoint_text}/"
    );
    println!("════════════════════════════════════\nCtrl-C to stop.\n");
}

pub(super) fn daemonize(children: Vec<std::process::Child>) -> Result<()> {
    debug_assert!(!children.is_empty());
    debug_assert!(!APP_PIDFILE.is_empty());

    let pids = children
        .iter()
        .map(|child| child.id().to_string())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(APP_PIDFILE, pids)?;
    std::mem::forget(children);
    println!("Server running in background. Stop with: scripts/serve-app.sh --stop");
    Ok(())
}

pub(super) fn stop_servers() -> Result<()> {
    let path = std::path::Path::new(APP_PIDFILE);
    if path.is_file() {
        for pid in std::fs::read_to_string(path)?.lines() {
            match std::process::Command::new("kill").arg(pid).status() {
                Ok(status) if status.success() => println!("Killed {pid}"),
                Ok(status) => eprintln!("kill {pid} exited with status {status}"),
                Err(error) => eprintln!("kill {pid} could not start: {error}"),
            }
        }
        std::fs::remove_file(path)?;
        println!("Servers stopped.");
    } else {
        println!("No PID file found at {APP_PIDFILE}");
    }
    Ok(())
}
fn wait_for_url(url: &str, attempts: u64) -> Result<()> {
    for _ in 0..attempts {
        if std::process::Command::new("curl")
            .args(["-s", "-o", "/dev/null", url])
            .status()
            .is_ok_and(|s| s.success())
        {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    Err(Error::Message(format!("ERROR: {url} did not become ready")))
}

pub(super) fn wait_children(mut children: Vec<std::process::Child>) -> Result<()> {
    let mut status = 0;
    for child in &mut children {
        let child_status = child.wait()?;
        if !child_status.success() && status == 0 {
            status = child_status.code().unwrap_or(1);
        }
    }
    if status == 0 {
        Ok(())
    } else {
        Err(Error::CommandFailed {
            program: "server child".to_string(),
            status,
        })
    }
}
