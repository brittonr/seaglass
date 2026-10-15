use super::*;

pub(super) fn create_dir_all(path: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(path).map_err(|source| Error::CreateDir {
        path: path.display().to_string(),
        source,
    })
}

pub(super) fn write_file(path: &std::path::Path, contents: &str) -> Result<()> {
    std::fs::write(path, contents).map_err(|source| Error::WriteFile {
        path: path.display().to_string(),
        source,
    })
}

pub(super) fn append_file(path: &std::path::Path, contents: &str) -> Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|source| Error::WriteFile {
            path: path.display().to_string(),
            source,
        })?;
    file.write_all(contents.as_bytes())
        .map_err(|source| Error::WriteFile {
            path: path.display().to_string(),
            source,
        })
}

pub(super) fn command_text(
    repo_root: &std::path::Path,
    program: &str,
    args: &[&str],
) -> Result<String> {
    let output = std::process::Command::new(program)
        .args(args)
        .current_dir(repo_root)
        .output()
        .map_err(|source| Error::Spawn {
            program: program.to_string(),
            source,
        })?;
    let stdout = String::from_utf8(output.stdout).map_err(|source| Error::Utf8 {
        program: program.to_string(),
        source,
    })?;
    Ok(stdout.trim().to_string())
}

pub(super) fn tempfile_like_dir(
    base: &std::path::Path,
    prefix: &str,
) -> std::io::Result<std::path::PathBuf> {
    for attempt in 0..1000_u32 {
        let candidate = base.join(format!("{prefix}.{}.{}", std::process::id(), attempt));
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not create unique temp directory",
    ))
}

pub(super) fn write_process_output(
    path: &std::path::Path,
    stdout: &[u8],
    stderr: &[u8],
) -> std::io::Result<()> {
    std::fs::write(path, [stdout, stderr].concat())
}

pub(super) fn append_raw(
    path: &std::path::Path,
    stdout: &[u8],
    stderr: &[u8],
) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new().append(true).open(path)?;
    file.write_all(stdout)?;
    file.write_all(stderr)
}

pub(super) fn append_gate_failure(
    state: &mut state::Rail,
    name: &str,
    status: i32,
    log: &std::path::Path,
    blocked: bool,
) -> Result<()> {
    debug_assert!(!state.report.as_os_str().is_empty());
    debug_assert!(!name.is_empty());

    let result_label = if blocked { "blocked" } else { "fail" };
    append_file(
        &state.report,
        &format!(
            "- result: {result_label} (exit {status})\n\n```text\n{}```\n\n",
            tail_lines(log, 80)?
        ),
    )?;
    if blocked {
        eprintln!("BLOCKED {name} (exit {status}); see {}", log.display());
        state.blocked += 1;
        state.blocked_gates.push(name.to_string());
    } else {
        eprintln!("FAIL {name} (exit {status}); see {}", log.display());
        state.failures += 1;
        state.failed_gates.push(name.to_string());
    }
    Ok(())
}

pub(super) fn tail_lines(path: &std::path::Path, count: usize) -> Result<String> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })?;
    let lines = text.lines().collect::<Vec<_>>();
    let start = lines.len().saturating_sub(count);
    Ok(lines[start..].join("\n") + "\n")
}

pub(super) fn slugify(name: &str) -> String {
    name.chars()
        .filter_map(|character| {
            if character.is_ascii_alphanumeric() {
                Some(character.to_ascii_lowercase())
            } else if character == ' ' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}
