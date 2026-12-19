#![cfg(unix)]

const CHILD_MARKER_ENV: &str = "SEAGLASS_TEST_TEMP_ALLOCATION_MARKER";

fn run_allocator(
    root: &std::path::Path,
    marker: &std::path::Path,
) -> Result<std::process::Output, std::io::Error> {
    std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "temporary::temporary_directory_never_reuses_another_process_directory",
        ])
        .env("TMPDIR", root)
        .env(CHILD_MARKER_ENV, marker)
        .output()
}

#[test]
fn temporary_directory_never_reuses_another_process_directory()
-> Result<(), Box<dyn std::error::Error>> {
    // Separate processes reset the naming counter; links transport paths losslessly.
    if let Some(marker) = std::env::var_os(CHILD_MARKER_ENV) {
        match seaglass_data_io::directory_ops::create_temp_directory_at("seaglass-freshness", 0) {
            Ok(path) => std::os::unix::fs::symlink(path, marker)?,
            Err(error) => std::fs::write(marker, error.to_string())?,
        }
        return Ok(());
    }

    let fixture = tempfile::tempdir()?;
    for case in ["directory", "symlink"] {
        let root = fixture.path().join(case);
        std::fs::create_dir(&root)?;
        let first_marker = fixture.path().join(format!("{case}-first"));
        let first = run_allocator(&root, &first_marker)?;
        assert!(first.status.success(), "first allocator failed: {first:?}");
        let allocated = std::fs::read_link(&first_marker)?;
        std::fs::write(allocated.join("sentinel"), b"preserved")?;

        let retained = if case == "symlink" {
            let retained = fixture.path().join("retained");
            std::fs::rename(&allocated, &retained)?;
            std::os::unix::fs::symlink(&retained, &allocated)?;
            retained
        } else {
            allocated.clone()
        };

        let second_marker = fixture.path().join(format!("{case}-second"));
        let second = run_allocator(&root, &second_marker)?;
        assert!(
            second.status.success(),
            "second allocator failed: {second:?}"
        );
        if std::fs::symlink_metadata(&second_marker)?
            .file_type()
            .is_symlink()
        {
            let next = std::fs::read_link(&second_marker)?;
            assert_ne!(
                next.canonicalize()?,
                retained.canonicalize()?,
                "{case}: successful allocation reused another process's directory"
            );
        }
        assert_eq!(std::fs::read(retained.join("sentinel"))?, b"preserved");
    }
    Ok(())
}
