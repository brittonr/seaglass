use super::*;
use std::io::Read;

pub(super) fn command_ok(command: &mut std::process::Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().to_string();
    let status = command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(RailError::CommandFailed {
            program,
            status: status.code().unwrap_or(FAILURE_EXIT),
        })
    }
}

pub(super) fn run_capture(
    command: &mut std::process::Command,
    stdout_path: &std::path::Path,
    stderr_path: &std::path::Path,
) -> Result<()> {
    let program = command.get_program().to_string_lossy().to_string();
    let output = command.output()?;
    std::fs::write(stdout_path, output.stdout)?;
    std::fs::write(stderr_path, output.stderr)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(RailError::CommandFailed {
            program,
            status: output.status.code().unwrap_or(FAILURE_EXIT),
        })
    }
}

pub(super) fn run_capture_allow_failure(
    command: &mut std::process::Command,
    stdout_path: &std::path::Path,
    stderr_path: &std::path::Path,
) -> Result<()> {
    let output = command.output()?;
    std::fs::write(stdout_path, output.stdout)?;
    std::fs::write(stderr_path, output.stderr)?;
    Ok(())
}

pub(super) fn pipe_command_to_command(
    producer: &mut std::process::Command,
    consumer: &mut std::process::Command,
    stdout_path: &std::path::Path,
    stderr_path: &std::path::Path,
) -> Result<()> {
    debug_assert!(!stdout_path.as_os_str().is_empty());
    debug_assert!(!stderr_path.as_os_str().is_empty());

    let producer_name = producer.get_program().to_string_lossy().to_string();
    let consumer_name = consumer.get_program().to_string_lossy().to_string();
    let mut producer_child = producer
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    let mut producer_stdout = producer_child
        .stdout
        .take()
        .ok_or_else(|| RailError::Message("producer stdout pipe missing".to_string()))?;
    let mut producer_stderr = producer_child
        .stderr
        .take()
        .ok_or_else(|| RailError::Message("producer stderr pipe missing".to_string()))?;
    let mut consumer_child = consumer
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    let mut consumer_stdin = consumer_child
        .stdin
        .take()
        .ok_or_else(|| RailError::Message("consumer stdin pipe missing".to_string()))?;
    let copy = std::thread::spawn(move || -> std::io::Result<()> {
        std::io::copy(&mut producer_stdout, &mut consumer_stdin)?;
        drop(consumer_stdin);
        Ok(())
    });
    let mut stderr = Vec::new();
    producer_stderr.read_to_end(&mut stderr)?;
    let producer_status = producer_child.wait()?;
    copy.join()
        .map_err(|_| RailError::Message("pipe copy thread panicked".to_string()))??;
    let consumer_output = wait_with_output(consumer_child)?;
    let mut combined_stdout = Vec::new();
    combined_stdout.extend_from_slice(&consumer_output.stdout);
    std::fs::write(stdout_path, combined_stdout)?;
    stderr.extend_from_slice(&consumer_output.stderr);
    std::fs::write(stderr_path, stderr)?;
    if !producer_status.success() {
        return Err(RailError::CommandFailed {
            program: producer_name,
            status: producer_status.code().unwrap_or(FAILURE_EXIT),
        });
    }
    if !consumer_output.status.success() {
        return Err(RailError::CommandFailed {
            program: consumer_name,
            status: consumer_output.status.code().unwrap_or(FAILURE_EXIT),
        });
    }
    Ok(())
}

fn wait_with_output(child: std::process::Child) -> std::io::Result<std::process::Output> {
    child.wait_with_output()
}
