use super::*;

pub(super) fn start_http_server(
    repo: &std::path::Path,
    config: &ServeAppConfig,
) -> Result<std::process::Child> {
    debug_assert!(!repo.as_os_str().is_empty());
    debug_assert!(!config.serve_endpoint_text.is_empty());

    println!(
        "Starting app HTTP server on port {}...",
        config.serve_endpoint_text
    );
    let address = format!("127.0.0.1:{}", config.serve_endpoint_text);
    // Refuse an existing listener before probing readiness: otherwise a
    // stale app could answer the probe while our new server fails to bind.
    let port_reservation = std::net::TcpListener::bind(address.as_str())
        .map_err(|error| Error::Message(format!("app HTTP port {address} unavailable: {error}")))?;
    drop(port_reservation);
    // Serve the freshly built WASM without network-dependent npx resolution.
    // Keep the child detached from a daemon caller's pipes without losing its
    // request logs or startup tracebacks.
    let log_dir = config.target.join("serve-app");
    std::fs::create_dir_all(&log_dir)?;
    let log_path = log_dir.join(format!("http-server-{}.log", config.serve_endpoint_text));
    let log = std::fs::File::create(&log_path)?;
    println!("  HTTP server log: {}", log_path.display());
    let mut http = std::process::Command::new("python3")
        .current_dir(repo)
        .args([
            "-m",
            "http.server",
            &config.serve_endpoint_text,
            "--bind",
            "127.0.0.1",
            "--directory",
            config.build_dir.to_str().unwrap_or(""),
        ])
        .stdout(std::process::Stdio::from(log.try_clone()?))
        .stderr(std::process::Stdio::from(log))
        .spawn()?;
    if let Err(error) = wait_for_url(
        &format!("http://127.0.0.1:{}/index.html", config.serve_endpoint_text),
        &mut http,
        15,
    ) {
        let _ = http.kill();
        let _ = http.wait();
        let log_contents = std::fs::read_to_string(&log_path)
            .unwrap_or_else(|log_error| format!("<could not read log: {log_error}>"));
        return Err(Error::Message(format!(
            "{error}\nHTTP server log ({}):\n{log_contents}",
            log_path.display()
        )));
    }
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
fn wait_for_url(url: &str, child: &mut std::process::Child, attempts: u64) -> Result<()> {
    for _ in 0..attempts {
        if let Some(status) = child.try_wait()? {
            return Err(Error::CommandFailed {
                program: "python3 -m http.server".to_string(),
                status: status.code().unwrap_or(1),
            });
        }
        if std::process::Command::new("curl")
            .args(["--fail", "--silent", "--max-time", "2", "-o", "/dev/null", url])
            .status()
            .is_ok_and(|status| status.success())
        {
            // A preexisting server on this port must not impersonate the
            // newly spawned one while it is still failing to bind.
            std::thread::sleep(std::time::Duration::from_millis(200));
            if child.try_wait()?.is_none() {
                return Ok(());
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occupied_browser_app_port_cannot_claim_readiness() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind occupied port");
        let port = listener.local_addr().expect("bound address").port();
        let repo = tempfile::tempdir().expect("temporary app");
        let config = ServeAppConfig {
            serve_endpoint_text: port.to_string(),
            build_profile: "wasm-dev".to_string(),
            target: repo.path().to_path_buf(),
            build_dir: repo.path().to_path_buf(),
        };
        let error = match start_http_server(repo.path(), &config) {
            Ok(mut child) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("an occupied port cannot serve the browser app");
            }
            Err(error) => error,
        };
        assert!(
            matches!(error, Error::Message(_)),
            "occupied port must be rejected before a stale server can answer readiness"
        );
    }
}
