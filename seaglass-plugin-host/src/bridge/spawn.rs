//! Single-shot OS process invocation and wall-clock deadline enforcement for `ProcessPortHost`.

use std::io::{Read, Write};
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;

const POLL_INTERVAL_MS: u64 = 10;
const MAX_ETXTBSY_ATTEMPTS: usize = 5;
const ETXTBSY_BACKOFF_MS: u64 = 5;
const MAX_STDERR_DRAIN_BYTES: u64 = 4096;

/// Host-authorized single-shot invocation target and resource bounds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SingleShotTarget<'a> {
    pub(crate) executable: &'a std::path::Path,
    pub(crate) args: &'a [String],
    pub(crate) timeout: std::time::Duration,
    pub(crate) max_response_bytes_u64: u64,
    pub(crate) max_response_bytes: usize,
    pub(crate) sandbox: seaglass_registry_model::ProcessPortSandboxPolicy,
    pub(crate) handoff_dir: Option<&'a std::path::Path>,
    pub(crate) inherited_fd: Option<std::ffi::c_int>,
    pub(crate) executable_blake3: Option<&'a str>,
}

struct PipeWorkers {
    writer: std::thread::JoinHandle<()>,
    reader: std::thread::JoinHandle<()>,
    stderr_drainer: std::thread::JoinHandle<()>,
    stdout_rx: std::sync::mpsc::Receiver<std::io::Result<Vec<u8>>>,
}

impl PipeWorkers {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "joins OS pipe worker threads at runtime"
        )
    )]
    fn join_all(self) {
        match self.writer.join() {
            Ok(()) | Err(_) => {}
        }
        match self.stderr_drainer.join() {
            Ok(()) | Err(_) => {}
        }
        match self.reader.join() {
            Ok(()) | Err(_) => {}
        }
    }
}

pub(crate) fn invoke_once(
    target: &SingleShotTarget<'_>,
    request: &seaglass_registry_model::ProcessPortRequest,
) -> Result<seaglass_registry_model::ProcessPortResponse, String> {
    debug_assert!(!target.timeout.is_zero());
    debug_assert!(target.max_response_bytes > 0);
    let payload = seaglass_registry_model::encode_process_port_request_json(request)
        .map_err(|error| error.message)?;
    let mut child = launch_child_executable(target)?;

    let workers = attach_pipe_workers(&mut child, payload, target.max_response_bytes_u64)?;
    let status = match wait_child_with_deadline(&mut child, target.timeout) {
        Ok(status) => status,
        Err(err) => {
            workers.join_all();
            return Err(err);
        }
    };
    let stdout_rx = workers.stdout_rx;
    match workers.writer.join() {
        Ok(()) | Err(_) => {}
    }
    match workers.stderr_drainer.join() {
        Ok(()) | Err(_) => {}
    }
    match workers.reader.join() {
        Ok(()) | Err(_) => {}
    }

    let raw_stdout = stdout_rx
        .recv()
        .map_err(|_| "process-port stdout reader failed".to_string())?
        .map_err(|_| "failed to read process-port stdout".to_string())?;

    if raw_stdout.len() > target.max_response_bytes {
        return Err("process-port response exceeded host max_response_bytes".to_string());
    }
    if !status.success() {
        return Err(format!(
            "process-port exited unsuccessfully (code={:?})",
            status.code()
        ));
    }
    seaglass_registry_model::decode_process_port_response_json(&raw_stdout)
        .map_err(|error| error.message)
}

fn attach_pipe_workers(
    child: &mut std::process::Child,
    payload: Vec<u8>,
    max_response_bytes_u64: u64,
) -> Result<PipeWorkers, String> {
    debug_assert!(max_response_bytes_u64 > 0);
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "process-port stdin pipe unavailable".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "process-port stdout pipe unavailable".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "process-port stderr pipe unavailable".to_string())?;

    let writer = std::thread::spawn(move || {
        if stdin.write_all(&payload).is_ok() {
            match stdin.flush() {
                Ok(()) | Err(_) => {}
            }
        }
    });

    let (stdout_tx, stdout_rx) = std::sync::mpsc::sync_channel(1);
    let max_read = max_response_bytes_u64.saturating_add(1);
    let reader = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let mut limited = stdout.take(max_read);
        let result = limited.read_to_end(&mut buffer).map(|_| buffer);
        match stdout_tx.send(result) {
            Ok(()) | Err(_) => {}
        }
    });

    let stderr_drainer = std::thread::spawn(move || {
        let mut sink = Vec::new();
        match stderr.take(MAX_STDERR_DRAIN_BYTES).read_to_end(&mut sink) {
            Ok(_) | Err(_) => {}
        }
    });

    debug_assert!(max_read > 0);
    Ok(PipeWorkers {
        writer,
        reader,
        stderr_drainer,
        stdout_rx,
    })
}

fn wait_child_with_deadline(
    child: &mut std::process::Child,
    timeout: std::time::Duration,
) -> Result<std::process::ExitStatus, String> {
    debug_assert!(!timeout.is_zero());
    let start = monotonic_now();
    debug_assert!(start.elapsed() <= std::time::Duration::from_secs(60));
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    kill_and_reap_child(child);
                    return Err("process-port timed out before completing request".to_string());
                }
                std::thread::sleep(std::time::Duration::from_millis(POLL_INTERVAL_MS));
            }
            Err(_) => {
                kill_and_reap_child(child);
                return Err("failed while waiting for process-port exit".to_string());
            }
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "out-of-process provider host enforces monotonic child wall-clock timeout deadlines outside deterministic cores"
    )
)]
fn monotonic_now() -> std::time::Instant {
    std::time::Instant::now()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "kills and reaps OS child process at runtime"
    )
)]
fn kill_and_reap_child(child: &mut std::process::Child) {
    match child.kill() {
        Ok(()) | Err(_) => {}
    }
    match child.wait() {
        Ok(_) | Err(_) => {}
    }
}

fn launch_child_executable(target: &SingleShotTarget<'_>) -> Result<std::process::Child, String> {
    debug_assert!(!target.executable.as_os_str().is_empty());
    debug_assert!(MAX_ETXTBSY_ATTEMPTS > 0);
    for attempt in 0..MAX_ETXTBSY_ATTEMPTS {
        let (mut command, _attested) =
            super::attest::build_verified_command(target.executable, target.executable_blake3)?;
        command
            .args(target.args)
            .env_clear()
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let _prepared_sandbox = super::confinement::configure_command_sandbox(
            &mut command,
            target.sandbox,
            target.handoff_dir,
        )?;
        #[cfg(target_os = "linux")]
        if let Some(fd) = target.inherited_fd {
            // SAFETY: Clears `FD_CLOEXEC` only on the host-sealed immutable memfd inside the
            // forked child before `exec`; async-signal-safe with zero heap allocations.
            unsafe {
                command.pre_exec(move || {
                    if super::sys::fcntl(fd, super::sys::F_SETFD, 0) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = target.inherited_fd;
        match command.spawn() {
            Ok(child) => return Ok(child),
            Err(error)
                if error.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && attempt.saturating_add(1) < MAX_ETXTBSY_ATTEMPTS =>
            {
                std::thread::sleep(std::time::Duration::from_millis(ETXTBSY_BACKOFF_MS));
            }
            Err(_) => return Err("failed to spawn process-port executable".to_string()),
        }
    }
    Err("failed to spawn process-port executable".to_string())
}
