//! The temporary trees the tests use are removed when their guard drops, also while a failing
//! test unwinds (a review finding on flyingrobots/wesley-parley-vous#9).

mod support;

#[test]
fn a_fresh_dir_is_removed_when_its_guard_drops() {
    let dir = support::fresh_dir("cleanup");
    let path = dir.to_path_buf();
    std::fs::write(path.join("file"), "x").expect("written");
    assert!(path.exists());
    drop(dir);
    assert!(!path.exists(), "{} was left behind", path.display());
}

#[test]
fn a_released_tree_is_removed_when_a_test_panics() {
    let path = std::panic::catch_unwind(|| {
        let dir = support::released(&["parley-vous.end"]);
        let path = dir.to_path_buf();
        std::panic::panic_any(path);
    })
    .expect_err("it panicked")
    .downcast::<std::path::PathBuf>()
    .expect("the path");
    assert!(!path.exists(), "{} was left behind", path.display());
}
