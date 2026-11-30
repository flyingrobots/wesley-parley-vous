//! A released-snapshot tree for the version check's tests.
//!
//! Parley-vous has released no message schema (it has no `schemas/released/`; see
//! `tests/fixtures/parley-vous/PROVENANCE.md`), so the tests release some themselves: each
//! hand-written schema is laid out as `<id>/<version>.schema.json`, its id and version read from
//! its own `$id`, in a new directory of its own.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A new, empty directory under the system temporary directory, unique to this process and call.
pub fn fresh_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "wesley-parley-vous-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("temporary directory");
    dir
}

/// A new released tree holding the hand-written schemas of the messages `ids` names, each at the
/// version its `$id` declares; every message when `ids` is empty.
pub fn released(ids: &[&str]) -> PathBuf {
    let dir = fresh_dir("released");
    let schemas = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/parley-vous/schemas");
    for entry in std::fs::read_dir(schemas).expect("schemas dir") {
        let text = std::fs::read_to_string(entry.expect("entry").path()).expect("schema");
        let value: serde_json::Value = serde_json::from_str(&text).expect("json");
        let id_url = value["$id"].as_str().expect("$id");
        let mut parts = id_url.rsplit('/');
        let version = parts.next().expect("version");
        let id = parts.next().expect("id");
        if ids.is_empty() || ids.contains(&id) {
            std::fs::create_dir_all(dir.join(id)).expect("id dir");
            std::fs::write(dir.join(id).join(format!("{version}.schema.json")), &text)
                .expect("snapshot");
        }
    }
    dir
}
