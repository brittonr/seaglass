#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
static TEMP_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn main() -> std::process::ExitCode {
    match run_fixtures() {
        Ok(()) => {
            println!("check-openspec-lifecycle fixtures passed");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("check-openspec-lifecycle fixtures failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run_fixtures() -> Result<(), Box<dyn std::error::Error>> {
    pass_with_cairn_lifecycle()?;
    pass_with_active_state()?;
    rejects_archived_state()?;
    rejects_missing_state()?;
    Ok(())
}

fn pass_with_cairn_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
    let temp = FixtureRoot::new("pass-cairn")?;
    std::fs::create_dir_all(temp.path().join(".cairn/changes/current-change"))?;

    let check_result = seaglass_script_tools::openspec::lifecycle::check(&options(temp.path()))?;
    if check_result.active_changes != vec!["current-change"] {
        return Err(format!(
            "unexpected Cairn active changes: {:?}",
            check_result.active_changes
        )
        .into());
    }
    Ok(())
}

fn pass_with_active_state() -> Result<(), Box<dyn std::error::Error>> {
    let temp = FixtureRoot::new("pass-active")?;
    make_base(temp.path())?;
    std::fs::create_dir_all(temp.path().join("openspec/changes/current-change"))?;
    write(
        &temp.path().join("openspec/changes/.drain-state.md"),
        "# Drain State\n- Current change: current-change\n- Current task: fixture\n- Status: verifying\n",
    )?;

    seaglass_script_tools::openspec::lifecycle::check(&options(temp.path()))?;
    Ok(())
}

fn rejects_archived_state() -> Result<(), Box<dyn std::error::Error>> {
    let temp = FixtureRoot::new("reject-archived")?;
    make_base(temp.path())?;
    std::fs::create_dir_all(
        temp.path()
            .join("openspec/changes/archive/2026-05-05-old-change"),
    )?;
    assert!(temp
        .path()
        .join("openspec/changes/archive/2026-05-05-old-change")
        .exists());
    assert!(temp.path().join("openspec/changes/archive").exists());
    write(
        &temp.path().join("openspec/changes/.drain-state.md"),
        "# Drain State\n- Current change: 2026-05-05-old-change\n- Current task: fixture\n- Status: verifying\n",
    )?;

    let error = seaglass_script_tools::openspec::lifecycle::check(&options(temp.path()))
        .expect_err("archived state fails");
    if !error
        .to_string()
        .contains("stale drain state points at archived change")
    {
        return Err(format!("unexpected archived-state error: {error}").into());
    }
    Ok(())
}

fn rejects_missing_state() -> Result<(), Box<dyn std::error::Error>> {
    let temp = FixtureRoot::new("reject-missing")?;
    make_base(temp.path())?;
    write(
        &temp.path().join("openspec/changes/.drain-state.md"),
        "# Drain State\n- Current change: missing-change\n- Current task: fixture\n- Status: verifying\n",
    )?;

    let error = seaglass_script_tools::openspec::lifecycle::check(&options(temp.path()))
        .expect_err("missing state fails");
    if !error
        .to_string()
        .contains("drain state points at missing active change")
    {
        return Err(format!("unexpected missing-state error: {error}").into());
    }
    Ok(())
}

struct FixtureRoot {
    path: std::path::PathBuf,
}

impl FixtureRoot {
    fn new(label: &str) -> Result<Self, std::io::Error> {
        let counter = TEMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "seaglass-openspec-lifecycle-{}-{label}-{counter}",
            std::process::id()
        ));
        if path.exists() {
            std::fs::remove_dir_all(&path)?;
        }
        std::fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for FixtureRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn make_base(root: &std::path::Path) -> Result<(), std::io::Error> {
    std::fs::create_dir_all(root.join("openspec/changes/archive"))
}

fn write(path: &std::path::Path, content: &str) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)
}

fn options(repo_root: &std::path::Path) -> seaglass_script_tools::openspec::lifecycle::Options {
    seaglass_script_tools::openspec::lifecycle::Options {
        repo_root: repo_root.to_path_buf(),
        skip_openspec_validate: true,
    }
}
