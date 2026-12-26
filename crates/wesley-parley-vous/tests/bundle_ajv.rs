//! An independent consumer of the schema bundle: Ajv2020 (flyingrobots/wesley-parley-vous#7).
//!
//! The bundle has no root `$id`, so a consumer reaches a message by the message's own `$id`. These
//! tests give Ajv the bundle with its root `$id` removed and check that all 20 messages resolve,
//! that real lines validate and a broken one does not. Ajv and its dependencies are installed with
//! `npm ci` from `tests/ajv/package-lock.json` into a temporary directory; off CI the tests skip when `npm` is missing, and on CI
//! (`CI` set) a missing `npm` fails them.

use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use serde_json::{json, Value};
use wesley_parley_vous::{catalog, json_schema};

#[allow(dead_code)] // not every test file uses every helper
mod support;

/// Exact, and more than two weeks old (released 2024-07-12).
const AJV: &str = "8.17.1";

/// `npm` and `node` runs share a cache, so they take turns.
static NPM: Mutex<()> = Mutex::new(());

const BOOTSTRAP: &str = r#"{"event":"run","t":1795352899887,"seq":0,"run":"01M81NYC9E28S33150VJB8ZP7E","tool":"count","v":"0.1.0","inv":"638c446f866624d00aed41b516d92549f87b0197871ae5db312b7edaa8051a16","paths":{"receipt":"/private/tmp/parley-emit-readme.Ra5U/work/.parley/receipts/01M81NYC9E28S33150VJB8ZP7E.jsonl"},"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.run.bootstrap","version":"1.0.0"}}"#;
const STEP: &str = r#"{"event":"receipt.step","t":1795352899890,"seq":2,"run":"01M81NYC9E28S33150VJB8ZP7E","decision":"counted 2 regular file(s)","because":"directories and special files are not files; only regular files count","detail":{"names":["b.txt","a.txt"]},"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.receipt.step","version":"1.0.0"}}"#;
const END: &str = r#"{"event":"end","t":1795352899890,"seq":4,"run":"01M81NYC9E28S33150VJB8ZP7E","status":0,"receipt":"/private/tmp/parley-emit-readme.Ra5U/work/.parley/receipts/01M81NYC9E28S33150VJB8ZP7E.jsonl","redacted":false,"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.end","version":"1.0.0"}}"#;

fn tool_present(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn ajv_resolves_every_message_by_id_from_the_bundle_without_a_root_id() {
    if !tool_present("npm") || !tool_present("node") {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must run the Ajv consumer; npm and node are required"
        );
        eprintln!("skipping the Ajv consumer: npm or node is not on PATH");
        return;
    }
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/parley-vous.graphql"),
    )
    .expect("sdl");
    let c = catalog(&wesley_core::lower_schema_sdl(&sdl).expect("lowers")).expect("valid");
    let mut bundle = json_schema::bundle(&c);
    bundle.as_object_mut().expect("object").remove("$id");
    let ids: Vec<String> = json_schema::documents(&c)
        .iter()
        .map(|d| d.value["$id"].as_str().expect("$id").to_owned())
        .collect();
    assert_eq!(ids.len(), 20);
    let mut end_broken: Value = serde_json::from_str(END).expect("json");
    end_broken.as_object_mut().expect("object").remove("status");
    let end_id = format!("{}parley-vous.end/1.0.0", json_schema::ID_BASE);
    let id_of = |name: &str, version: &str| format!("{}{name}/{version}", json_schema::ID_BASE);
    let cases = json!([
        {"id": id_of("parley-vous.run.bootstrap", "1.0.0"), "value": serde_json::from_str::<Value>(BOOTSTRAP).unwrap(), "valid": true},
        {"id": id_of("parley-vous.receipt.step", "1.0.0"), "value": serde_json::from_str::<Value>(STEP).unwrap(), "valid": true},
        {"id": end_id, "value": serde_json::from_str::<Value>(END).unwrap(), "valid": true},
        {"id": end_id, "value": end_broken, "valid": false},
    ]);

    let _turn = NPM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Ajv and every dependency are exact: `npm ci` installs tests/ajv/package-lock.json as it is.
    let dir = support::fresh_dir("ajv");
    let locked = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ajv");
    for file in ["package.json", "package-lock.json"] {
        std::fs::copy(locked.join(file), dir.join(file)).expect("lockfile copied");
    }
    // In the directory, not with --prefix: with --prefix npm ci reads the project as unlocked.
    let install = Command::new("npm")
        .current_dir(&*dir)
        .args(["ci", "--ignore-scripts", "--no-audit", "--no-fund"])
        .output()
        .expect("npm runs");
    assert!(
        install.status.success(),
        "npm ci (ajv@{AJV}): {}{}",
        String::from_utf8_lossy(&install.stdout),
        String::from_utf8_lossy(&install.stderr)
    );
    let input = dir.join("input.json");
    std::fs::write(
        &input,
        serde_json::to_string(&json!({"bundle": bundle, "ids": ids, "cases": cases})).unwrap(),
    )
    .expect("input");
    let run = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ajv/consume.cjs"))
        .arg(&input)
        .env("NODE_PATH", dir.join("node_modules"))
        .output()
        .expect("node runs");
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let out: Value = serde_json::from_slice(&run.stdout).expect("Ajv's answer is JSON");
    for id in &ids {
        assert_eq!(
            out["resolved"][id],
            json!(true),
            "Ajv does not resolve {id}"
        );
        assert_eq!(
            out["empty_object_valid"][id],
            json!(false),
            "{id} accepts {{}}: Ajv resolved something other than the message's schema"
        );
    }
    for case in out["cases"].as_array().expect("cases") {
        assert_eq!(case["valid"], case["expected"], "{case}");
    }
}
