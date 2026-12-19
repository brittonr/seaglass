const STALE_TEST_AGE_SECONDS: u64 = 172_800;

#[test]
fn stale_stdlib_directories_are_swept_but_fresh_and_unrelated_ones_survive() {
    let base = tempfile::tempdir().expect("temp base should build");
    let stale = base
        .path()
        .join(format!("{}{}", super::STDLIB_DIR_PREFIX, "stale"));
    let fresh = base
        .path()
        .join(format!("{}{}", super::STDLIB_DIR_PREFIX, "fresh"));
    let unrelated = base.path().join("seaglass-other-cache");
    for dir in [&stale, &fresh, &unrelated] {
        std::fs::create_dir_all(dir).expect("fixture directory should build");
    }
    let now = std::fs::metadata(&fresh)
        .and_then(|meta| meta.modified())
        .expect("fresh directory should report modification time");
    let old = now
        .checked_sub(std::time::Duration::from_secs(STALE_TEST_AGE_SECONDS))
        .expect("stale timestamp should fit in SystemTime");
    let times = std::fs::FileTimes::new().set_modified(old);
    std::fs::File::open(&stale)
        .and_then(|file| file.set_times(times))
        .expect("stale directory should take an old modification time");

    super::sweep_stale_stdlib_dirs_in(base.path(), now, super::STALE_STDLIB_DIR_AGE);

    assert!(!stale.exists(), "an ownerless old directory is removed");
    assert!(
        fresh.exists(),
        "a fresh directory belongs to a live evaluation"
    );
    assert!(unrelated.exists(), "only the stdlib prefix is swept");
}
