//! Bounded, fail-closed persistent NDJSON session engine for `seaglass.process-port.v1`.
//!
//! Spawns a single host-authorized child process with `env_clear()` and `stderr(Stdio::null())`,
//! exchanges single-line canonical JSON frames over stdin/stdout, caps every inbound frame at
//! `max_response_bytes`, enforces per-RPC deadlines, and unconditionally kills and reaps the
//! child on any framing/protocol/timeout failure or on `Drop`.

use std::io::Write;

const READER_JOIN_GRACE_MS: u64 = 100;

/// Persistent single-child NDJSON RPC session for an out-of-process provider port.
#[derive(Debug)]
pub struct PersistentProcessPort {
    child: Option<std::process::Child>,
    stdin: Option<std::process::ChildStdin>,
    rx: Option<std::sync::mpsc::Receiver<super::framing::ReaderFrame>>,
    reader_done: Option<std::sync::mpsc::Receiver<()>>,
    reader: Option<std::thread::JoinHandle<()>>,
    poisoned: bool,
}

impl PersistentProcessPort {
    /// Spawn a persistent NDJSON child process with `env_clear()` and bounded stdout framing.
    pub fn spawn(
        executable: &std::path::Path,
        args: &[String],
        max_response_bytes: u64,
    ) -> Result<Self, String> {
        Self::spawn_with_sandbox(
            executable,
            args,
            max_response_bytes,
            seaglass_registry_model::ProcessPortSandboxPolicy::None,
            None,
        )
    }

    /// Spawn a persistent NDJSON child process with explicit OS confinement policy.
    pub fn spawn_with_sandbox(
        executable: &std::path::Path,
        args: &[String],
        max_response_bytes: u64,
        sandbox: seaglass_registry_model::ProcessPortSandboxPolicy,
        handoff_dir: Option<&std::path::Path>,
    ) -> Result<Self, String> {
        let spec = super::framing::PersistentSpawnSpec {
            executable,
            args,
            sandbox,
            handoff_dir,
            executable_blake3: None,
        };
        Self::spawn_attested(&spec, max_response_bytes)
    }

    /// Spawn a persistent NDJSON child process with OS confinement and optional BLAKE3 pinning.
    pub(crate) fn spawn_attested(
        spec: &super::framing::PersistentSpawnSpec<'_>,
        max_response_bytes: u64,
    ) -> Result<Self, String> {
        let max_bytes = usize::try_from(max_response_bytes).map_err(|_| {
            "process-port max_response_bytes exceeds host address space".to_string()
        })?;
        debug_assert!(max_bytes > 0);
        let mut child = super::framing::spawn_persistent_child(spec)?;
        let Some(stdin) = child.stdin.take() else {
            super::framing::kill_and_reap(&mut child);
            return Err("process-port stdin pipe unavailable".to_string());
        };
        let Some(stdout) = child.stdout.take() else {
            super::framing::kill_and_reap(&mut child);
            return Err("process-port stdout pipe unavailable".to_string());
        };

        let channels = super::framing::spawn_stdout_reader(stdout, max_bytes);

        let session = Self {
            child: Some(child),
            stdin: Some(stdin),
            rx: Some(channels.frame_rx),
            reader_done: Some(channels.done_rx),
            reader: Some(channels.reader),
            poisoned: false,
        };
        debug_assert!(!session.poisoned);
        Ok(session)
    }

    /// Returns `true` once the session has been torn down due to an error or timeout.
    pub const fn is_poisoned(&self) -> bool {
        self.poisoned
    }

    /// Return the live OS PID of the persistent child process, when running.
    pub(crate) fn child_pid(&self) -> Option<u32> {
        self.child.as_ref().map(std::process::Child::id)
    }

    /// Explicitly tear down and poison the session after a mid-stream protocol failure.
    pub(crate) fn poison(&mut self) {
        self.teardown();
    }

    /// Execute one newline-delimited JSON RPC against the live child process.
    ///
    /// Fails closed and tears down + poisons the session on any write error, timeout,
    /// oversized frame, unexpected EOF, unsolicited frame, child exit, or malformed JSON.
    pub fn call(
        &mut self,
        request: &seaglass_registry_model::ProcessPortRequest,
        timeout: std::time::Duration,
    ) -> Result<seaglass_registry_model::ProcessPortResponse, String> {
        debug_assert!(!timeout.is_zero());
        if self.poisoned {
            return Err(
                "persistent process-port session is poisoned after prior failure".to_string(),
            );
        }

        self.ensure_ready_for_call()?;
        self.write_ndjson_request(request)?;
        let line = self.read_ndjson_response(timeout)?;

        match seaglass_registry_model::decode_process_port_response_json(&line) {
            Ok(response) => {
                debug_assert!(!self.poisoned);
                Ok(response)
            }
            Err(error) => {
                self.teardown();
                Err(error.message)
            }
        }
    }

    fn write_ndjson_request(
        &mut self,
        request: &seaglass_registry_model::ProcessPortRequest,
    ) -> Result<(), String> {
        let mut payload = seaglass_registry_model::encode_process_port_request_json(request)
            .map_err(|error| {
                self.teardown();
                error.message
            })?;
        if payload.contains(&b'\n') {
            self.teardown();
            return Err("process-port request JSON must be single-line NDJSON".to_string());
        }
        payload.push(b'\n');

        let write_ok = match self.stdin.as_mut() {
            Some(stdin) => stdin.write_all(&payload).and_then(|()| stdin.flush()),
            None => {
                self.teardown();
                return Err("persistent process-port stdin pipe unavailable".to_string());
            }
        };
        if write_ok.is_err() {
            self.teardown();
            return Err("failed to write request to persistent process-port stdin".to_string());
        }
        Ok(())
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "blocks on runtime mpsc channel receive with timeout"
        )
    )]
    fn read_ndjson_response(&mut self, timeout: std::time::Duration) -> Result<Vec<u8>, String> {
        let recv_result = match self.rx.as_ref() {
            Some(rx) => rx.recv_timeout(timeout),
            None => {
                self.teardown();
                return Err("persistent process-port stdout receiver unavailable".to_string());
            }
        };

        match recv_result {
            Ok(super::framing::ReaderFrame::Line(bytes)) => Ok(bytes),
            Ok(super::framing::ReaderFrame::Oversized) => {
                self.teardown();
                Err("process-port response exceeded host max_response_bytes".to_string())
            }
            Ok(super::framing::ReaderFrame::Eof)
            | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                self.teardown();
                Err("persistent process-port closed stdout unexpectedly (EOF)".to_string())
            }
            Ok(super::framing::ReaderFrame::IoError) => {
                self.teardown();
                Err("failed to read persistent process-port stdout".to_string())
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                self.teardown();
                Err("process-port timed out before completing request".to_string())
            }
        }
    }

    fn ensure_ready_for_call(&mut self) -> Result<(), String> {
        debug_assert!(!self.poisoned);
        let child_state = match self.child.as_mut() {
            Some(child) => child.try_wait(),
            None => {
                self.teardown();
                return Err("persistent process-port child is no longer running".to_string());
            }
        };
        match child_state {
            Ok(None) => {}
            Ok(Some(status)) => {
                self.teardown();
                return Err(format!(
                    "persistent process-port exited unexpectedly (code={:?})",
                    status.code()
                ));
            }
            Err(_) => {
                self.teardown();
                return Err("failed to inspect persistent process-port child status".to_string());
            }
        }

        let pending = match self.rx.as_ref() {
            Some(rx) => rx.try_recv(),
            None => {
                self.teardown();
                return Err("persistent process-port stdout receiver unavailable".to_string());
            }
        };
        match pending {
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                debug_assert!(self.child.is_some());
                Ok(())
            }
            Ok(super::framing::ReaderFrame::Oversized) => {
                self.teardown();
                Err("process-port response exceeded host max_response_bytes".to_string())
            }
            Ok(super::framing::ReaderFrame::Eof)
            | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.teardown();
                Err("persistent process-port closed stdout unexpectedly (EOF)".to_string())
            }
            Ok(super::framing::ReaderFrame::IoError) => {
                self.teardown();
                Err("failed to read persistent process-port stdout".to_string())
            }
            Ok(super::framing::ReaderFrame::Line(_)) => {
                self.teardown();
                Err("persistent process-port emitted unsolicited stdout frame".to_string())
            }
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "terminates OS child process and joins reader thread"
        )
    )]
    fn teardown(&mut self) {
        self.poisoned = true;
        self.stdin = None;
        self.rx = None;
        if let Some(mut child) = self.child.take() {
            super::framing::kill_and_reap(&mut child);
        }
        if let Some(handle) = self.reader.take() {
            let has_reader_exited = self.reader_done.take().is_none_or(|done_rx| {
                !matches!(
                    done_rx.recv_timeout(std::time::Duration::from_millis(READER_JOIN_GRACE_MS)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                )
            });
            if has_reader_exited {
                match handle.join() {
                    Ok(()) | Err(_) => {}
                }
            }
        }
    }
}

impl Drop for PersistentProcessPort {
    fn drop(&mut self) {
        self.teardown();
    }
}
