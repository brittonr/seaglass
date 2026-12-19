//! Bounded NDJSON stdout frame reader and child spawn/reap helpers for persistent sessions.

use std::io::BufRead;

const MAX_ETXTBSY_ATTEMPTS: usize = 5;
const ETXTBSY_BACKOFF_MS: u64 = 5;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReaderFrame {
    Line(Vec<u8>),
    Oversized,
    Eof,
    IoError,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "reaps OS child processes via std::process::Child runtime methods"
    )
)]
pub(crate) fn kill_and_reap(child: &mut std::process::Child) {
    match child.try_wait() {
        Ok(Some(_)) => {}
        Ok(None) | Err(_) => {
            match child.kill() {
                Ok(()) | Err(_) => {}
            }
            match child.wait() {
                Ok(_) | Err(_) => {}
            }
        }
    }
}

pub(crate) struct PersistentSpawnSpec<'a> {
    pub(crate) executable: &'a std::path::Path,
    pub(crate) args: &'a [String],
    pub(crate) sandbox: seaglass_registry_model::ProcessPortSandboxPolicy,
    pub(crate) handoff_dir: Option<&'a std::path::Path>,
    pub(crate) executable_blake3: Option<&'a str>,
}

pub(crate) fn spawn_persistent_child(
    spec: &PersistentSpawnSpec<'_>,
) -> Result<std::process::Child, String> {
    debug_assert!(!spec.executable.as_os_str().is_empty());
    debug_assert!(MAX_ETXTBSY_ATTEMPTS > 0);
    for attempt in 0..MAX_ETXTBSY_ATTEMPTS {
        let (mut command, _attested) =
            super::attest::build_verified_command(spec.executable, spec.executable_blake3)?;
        command
            .args(spec.args)
            .env_clear()
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        let _prepared_sandbox = super::confinement::configure_command_sandbox(
            &mut command,
            spec.sandbox,
            spec.handoff_dir,
        )?;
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

pub(crate) struct ReaderChannels {
    pub(crate) frame_rx: std::sync::mpsc::Receiver<ReaderFrame>,
    pub(crate) done_rx: std::sync::mpsc::Receiver<()>,
    pub(crate) reader: std::thread::JoinHandle<()>,
}

pub(crate) fn spawn_stdout_reader(
    stdout: std::process::ChildStdout,
    max_bytes: usize,
) -> ReaderChannels {
    debug_assert!(max_bytes > 0);
    let (frame_tx, frame_rx) = std::sync::mpsc::sync_channel(1);
    let (done_tx, done_rx) = std::sync::mpsc::sync_channel::<()>(1);
    let reader = std::thread::spawn(move || {
        let _done_guard = done_tx;
        let mut buffered = std::io::BufReader::new(stdout);
        loop {
            let frame = read_bounded_ndjson_line(&mut buffered, max_bytes);
            let is_terminal = !matches!(frame, ReaderFrame::Line(_));
            if frame_tx.send(frame).is_err() || is_terminal {
                break;
            }
        }
    });
    ReaderChannels {
        frame_rx,
        done_rx,
        reader,
    }
}

/// Read one `\n`-delimited frame whose payload (after trimming trailing `\r\n`) is at most
/// `max_response_bytes`, never allocating or buffering more than `max_response_bytes + 1` bytes.
pub(crate) fn read_bounded_ndjson_line<R: BufRead>(
    reader: &mut R,
    max_response_bytes: usize,
) -> ReaderFrame {
    debug_assert!(max_response_bytes > 0);
    let max_with_cr = max_response_bytes.saturating_add(1);
    let mut line = Vec::new();
    loop {
        let available = match reader.fill_buf() {
            Ok([]) => return ReaderFrame::Eof,
            Ok(chunk) => chunk,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return ReaderFrame::IoError,
        };
        if let Some(newline_idx) = available.iter().position(|&byte| byte == b'\n') {
            if line.len().saturating_add(newline_idx) > max_with_cr {
                return ReaderFrame::Oversized;
            }
            line.extend_from_slice(&available[..newline_idx]);
            reader.consume(newline_idx.saturating_add(1));
            if line.ends_with(b"\r") {
                line.pop();
            }
            if line.len() > max_response_bytes {
                return ReaderFrame::Oversized;
            }
            debug_assert!(line.len() <= max_response_bytes);
            return ReaderFrame::Line(line);
        }

        let remaining_budget = max_with_cr.saturating_sub(line.len());
        if available.len() > remaining_budget {
            return ReaderFrame::Oversized;
        }
        let chunk_len = available.len();
        line.extend_from_slice(available);
        reader.consume(chunk_len);
        if line.len() == max_with_cr && !line.ends_with(b"\r") {
            return ReaderFrame::Oversized;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bounded_ndjson_reader_enforces_exact_limits_and_crlf() {
        let mut cursor = std::io::Cursor::new(b"1234\n1234\r\n12345\n".to_vec());
        assert_eq!(
            super::read_bounded_ndjson_line(&mut cursor, 4),
            super::ReaderFrame::Line(b"1234".to_vec())
        );
        assert_eq!(
            super::read_bounded_ndjson_line(&mut cursor, 4),
            super::ReaderFrame::Line(b"1234".to_vec())
        );
        assert_eq!(
            super::read_bounded_ndjson_line(&mut cursor, 4),
            super::ReaderFrame::Oversized
        );
    }

    #[test]
    fn bounded_ndjson_reader_rejects_unterminated_oversized_and_eof() {
        let mut oversized_no_newline = std::io::Cursor::new(vec![b'x'; 256]);
        assert_eq!(
            super::read_bounded_ndjson_line(&mut oversized_no_newline, 64),
            super::ReaderFrame::Oversized
        );

        let mut eof_mid_frame = std::io::Cursor::new(b"partial".to_vec());
        assert_eq!(
            super::read_bounded_ndjson_line(&mut eof_mid_frame, 64),
            super::ReaderFrame::Eof
        );

        let mut clean_eof = std::io::Cursor::new(Vec::<u8>::new());
        assert_eq!(
            super::read_bounded_ndjson_line(&mut clean_eof, 64),
            super::ReaderFrame::Eof
        );
    }
}
