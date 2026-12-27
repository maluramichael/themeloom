//! Access to the real Windows XP files some tests run against. They are
//! copyrighted and never part of the repository: put them in a folder
//! `themeloom-fixtures` next to the repository, or point `THEMELOOM_FIXTURES`
//! at them.
//!
//! Tests that call into this crate are marked `#[ignore = "needs fixture ..."]`
//! and run with `cargo test --workspace -- --include-ignored`. A missing file
//! is a panic, never a silent pass.

use std::path::PathBuf;

/// Path of the fixture `name`. Panics if it does not exist.
#[track_caller]
pub fn fixture_path(name: &str) -> PathBuf {
    let dir = std::env::var_os("THEMELOOM_FIXTURES")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../themeloom-fixtures")
        });
    let path = dir.join(name);
    assert!(
        path.is_file(),
        "fixture {name} not found at {}, set THEMELOOM_FIXTURES to the folder that holds it",
        path.display()
    );
    path
}

/// Contents of the fixture `name`. Panics if it cannot be read.
#[track_caller]
pub fn fixture(name: &str) -> Vec<u8> {
    let path = fixture_path(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
