//! The TypeScript bindings of a tool's messages (flyingrobots/wesley-parley-vous#1): the `emits`
//! entry, a typed emit function and a typed reader for each message, generated against the public
//! surface of Parley-vous's `parley-vous/write` and `parley-vous/read`.
//!
//! The type checks and the run need a Parley-vous checkout at the commit `PARLEY_VOUS_COMMIT`
//! names, in `PARLEY_VOUS_BINDINGS_DIR`, with its dependencies installed (`bun install`). Without it they
//! skip, unless `PARLEY_VOUS_BINDINGS_REQUIRE` is set, which the `checks` workflow does. The release
//! gate and the end-to-end image set neither, and skip them.

#[allow(dead_code)] // not every test file uses every helper
mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use wesley_parley_vous::{bindings, catalog, json_schema, typescript};

/// The Parley-vous commit whose public API the checks run against.
const PARLEY_VOUS_COMMIT: &str = "7e597408f154ccba38c13969145e195d734bc406";

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn catalog_of(fixture: &str) -> wesley_parley_vous::model::Catalog {
    let sdl =
        std::fs::read_to_string(manifest().join("tests/fixtures/tool").join(fixture)).expect("sdl");
    let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
    catalog(&ir).expect("valid")
}

fn bindings_of(fixture: &str) -> String {
    bindings::render(&catalog_of(fixture), "./messages.generated").expect("renders")
}

fn types_of(fixture: &str) -> String {
    typescript::render(&catalog_of(fixture)).expect("renders")
}

fn golden(dir: &str, name: &str, printed: &str) {
    let path = manifest()
        .join("tests/golden/bindings")
        .join(dir)
        .join(name);
    if std::env::var_os("WESLEY_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, printed).expect("golden written");
    }
    assert_eq!(
        printed,
        std::fs::read_to_string(&path).expect("golden"),
        "{}",
        path.display()
    );
}

#[test]
fn the_modules_match_their_goldens() {
    for (fixture, dir) in [
        ("count.graphql", "count"),
        ("wide.graphql", "wide"),
        ("proto.graphql", "proto"),
        ("refs.graphql", "refs"),
        ("shadow.graphql", "shadow"),
    ] {
        golden(dir, "messages.generated.ts", &types_of(fixture));
        golden(dir, "bindings.generated.ts", &bindings_of(fixture));
    }
}

#[test]
fn rendering_is_deterministic() {
    assert_eq!(bindings_of("wide.graphql"), bindings_of("wide.graphql"));
}

#[test]
fn the_count_module_has_the_three_things_for_the_message() {
    let ts = bindings_of("count.graphql");
    for needle in [
        "import type { EmittedType, Run } from \"parley-vous/write\";",
        "import { schemaRef, type SchemaRef } from \"parley-vous/read\";",
        "import type { CountResult as Message0 } from \"./messages.generated\";",
        "export const countResultSchema: Record<string, unknown> = {",
        "export const countResultEmits: EmittedType = {",
        "export function emitCountResult(run: Run, fields: CountResultFields): number {",
        "return run.result({",
        "export function readCountResult(line: unknown): Read<Message0> {",
    ] {
        assert!(ts.contains(needle), "missing {needle:?} in\n{ts}");
    }
}

#[test]
fn a_protocol_message_has_a_reader_and_no_emit_function() {
    let ts = bindings_of("wide.graphql");
    assert!(ts.contains("export function readWarned("), "{ts}");
    assert!(!ts.contains("emitWarned"), "{ts}");
    assert!(!ts.contains("warnedEmits"), "{ts}");
    assert!(
        ts.contains("export function emitDone(run: Run): number {"),
        "{ts}"
    );
}

#[test]
fn a_specifier_with_a_quote_is_quoted_by_the_printer() {
    let ts = bindings::render(&catalog_of("count.graphql"), "./a\"b").expect("renders");
    assert!(ts.contains("from './a\"b';"), "{ts}");
}

#[test]
fn two_names_that_collide_are_refused() {
    // `Foo` and `foo` both make `fooSchema`.
    let sdl = r#"
type SchemaRef @parley_vous_closed { id: String! version: String! }
type Foo @parley_vous_message(id: "x.foo", version: "1.0.0", title: "x foo") @parley_vous_open {
  event: String! @parley_vous_const(string: "result")
  _schema: SchemaRef! @parley_vous_message_ref
}
type foo @parley_vous_message(id: "x.foo2", version: "1.0.0", title: "x foo2") @parley_vous_open {
  event: String! @parley_vous_const(string: "result")
  _schema: SchemaRef! @parley_vous_message_ref
}
"#;
    let ir = wesley_core::lower_schema_sdl(sdl).expect("lowers");
    let err = bindings::render(&catalog(&ir).expect("valid"), "./m").expect_err("refused");
    assert!(err.to_string().contains("fooSchema"), "{err}");
}

// ---- the real package ----------------------------------------------------------------------

/// The one TypeScript every run uses.
const TYPESCRIPT: &str = "typescript@5.9.3";

static NPX: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The checkout, or `None` off CI when none is named.
fn checkout() -> Option<PathBuf> {
    match std::env::var_os("PARLEY_VOUS_BINDINGS_DIR") {
        Some(dir) => {
            // Absolute, since the tsconfig that names it lives in another directory.
            let dir = std::fs::canonicalize(PathBuf::from(&dir)).unwrap_or_else(|e| {
                panic!(
                    "PARLEY_VOUS_BINDINGS_DIR {}: {e}",
                    PathBuf::from(&dir).display()
                )
            });
            let head = Command::new("git")
                .args(["-C"])
                .arg(&dir)
                .args(["rev-parse", "HEAD"])
                .output()
                .expect("git runs");
            let head = String::from_utf8_lossy(&head.stdout).trim().to_owned();
            assert_eq!(
                head, PARLEY_VOUS_COMMIT,
                "PARLEY_VOUS_BINDINGS_DIR is at {head}, not at the pinned commit {PARLEY_VOUS_COMMIT}"
            );
            assert!(
                dir.join("node_modules").is_dir(),
                "run `bun install` in {}",
                dir.display()
            );
            Some(dir)
        }
        None => {
            assert!(
                std::env::var_os("PARLEY_VOUS_BINDINGS_REQUIRE").is_none(),
                "PARLEY_VOUS_BINDINGS_REQUIRE is set, so the bindings must be checked against Parley-vous at {PARLEY_VOUS_COMMIT}: set PARLEY_VOUS_BINDINGS_DIR"
            );
            eprintln!("skipping: PARLEY_VOUS_BINDINGS_DIR names no Parley-vous checkout");
            None
        }
    }
}

/// A directory that mirrors the goldens (`count/`, `wide/`), the type tests (`pass/`, `fail/`)
/// and the scripts of the run (in `count/`), with a tsconfig that resolves `parley-vous/write` and
/// `parley-vous/read` to the checkout's public entries.
fn workspace() -> support::TempTree {
    let work = support::fresh_dir("bindings");
    let tests = manifest().join("tests/typescript/bindings");
    for (dir, from) in [
        ("count", "count"),
        ("wide", "wide"),
        ("proto", "proto"),
        ("refs", "refs"),
        ("shadow", "shadow"),
    ] {
        std::fs::create_dir_all(work.join(dir)).expect("dir");
        for name in ["messages.generated.ts", "bindings.generated.ts"] {
            std::fs::copy(
                manifest()
                    .join("tests/golden/bindings")
                    .join(from)
                    .join(name),
                work.join(dir).join(name),
            )
            .expect("copy golden");
        }
    }
    for (sub, into) in [("pass", "pass"), ("fail", "fail"), ("run", "count")] {
        std::fs::create_dir_all(work.join(into)).expect("dir");
        for entry in std::fs::read_dir(tests.join(sub)).expect("dir") {
            let path = entry.expect("entry").path();
            std::fs::copy(&path, work.join(into).join(path.file_name().expect("name")))
                .expect("copy");
        }
    }
    work
}

/// Type-checks `files` of `work` under `--strict` against the checkout's public entries.
fn tsc(checkout: &Path, work: &Path, files: &[&str]) -> std::process::Output {
    let _one_at_a_time = NPX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let package = checkout.join("packages/parley-vous/src");
    let config = serde_json::json!({
        "compilerOptions": {
            "target": "ES2022", "module": "ESNext", "moduleResolution": "bundler",
            "allowImportingTsExtensions": true, "noEmit": true, "strict": true,
            "noUncheckedIndexedAccess": true, "skipLibCheck": true,
            "typeRoots": [checkout.join("node_modules/@types"), checkout.join("node_modules")],
            "types": ["bun-types"],
            "baseUrl": ".",
            "paths": {
                "parley-vous/write": [package.join("write/index.ts")],
                "parley-vous/read": [package.join("read/index.ts")]
            }
        },
        "files": files,
    });
    std::fs::write(work.join("tsconfig.json"), config.to_string()).expect("tsconfig");
    Command::new("npx")
        .current_dir(work)
        .args(["--yes", "-p", TYPESCRIPT, "tsc", "-p", "tsconfig.json"])
        .output()
        .expect("tsc runs")
}

/// The tsconfig `bun` reads to resolve `parley-vous/write` and `parley-vous/read`.
fn write_runtime_config(checkout: &Path, work: &Path) {
    let config = serde_json::json!({
        "compilerOptions": {
            "baseUrl": ".",
            "paths": {
                "parley-vous/write": [checkout.join("packages/parley-vous/src/write/index.ts")],
                "parley-vous/read": [checkout.join("packages/parley-vous/src/read/index.ts")]
            }
        }
    });
    std::fs::write(work.join("tsconfig.json"), config.to_string()).expect("tsconfig");
}

#[test]
fn the_goldens_and_their_valid_uses_type_check_under_strict() {
    let Some(checkout) = checkout() else { return };
    let work = workspace();
    let o = tsc(
        &checkout,
        &work,
        &[
            "count/messages.generated.ts",
            "count/bindings.generated.ts",
            "count/run_count.ts",
            "count/accept.ts",
            "wide/messages.generated.ts",
            "wide/bindings.generated.ts",
            "proto/messages.generated.ts",
            "proto/bindings.generated.ts",
            "count/proto_schema.ts",
            "count/emit_own.ts",
            "count/emit_refs.ts",
            "count/run_marked.ts",
            "count/emit_cycle.ts",
            "count/accept_marked.ts",
            "refs/messages.generated.ts",
            "refs/bindings.generated.ts",
            "pass/count.ts",
            "pass/wide.ts",
            "pass/refs.ts",
            "shadow/messages.generated.ts",
            "shadow/bindings.generated.ts",
            "pass/shadow.ts",
        ],
    );
    assert!(
        o.status.success(),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

#[test]
fn each_invalid_use_is_a_type_error() {
    let Some(checkout) = checkout() else { return };
    let work = workspace();
    for (fixture, code) in [
        ("missing_required.ts", "TS2345"),
        ("wrong_type.ts", "TS2322"),
        ("envelope_given.ts", "TS2322"),
        ("no_emit_for_protocol.ts", "TS2305"),
        ("variable_with_envelope_key.ts", "TS2345"),
        ("whole_line.ts", "TS2345"),
        ("marker_wrong.ts", "TS2322"),
        ("identity_given.ts", "TS2322"),
        ("enum_event_omitted.ts", "TS2345"),
    ] {
        let file = format!("fail/{fixture}");
        let o = tsc(&checkout, &work, &[&file]);
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(
            !o.status.success() && out.contains(code),
            "{fixture}: expected {code}, got:\n{out}"
        );
        // Only the fixture's own error: the generated modules are clean.
        assert!(
            !out.contains("generated.ts("),
            "{fixture}: an error inside a generated module:\n{out}"
        );
    }
}

#[test]
fn a_line_the_emit_function_writes_is_accepted_by_parley_vous() {
    let Some(checkout) = checkout() else { return };
    let work = workspace();
    write_runtime_config(&checkout, &work);
    let state = support::fresh_dir("bindings-state");
    let cwd = support::fresh_dir("bindings-cwd");
    std::fs::write(cwd.join("a.txt"), "a").expect("file");
    std::fs::write(cwd.join("b.txt"), "b").expect("file");
    let ran = Command::new("bun")
        .arg(work.join("count/run_count.ts"))
        .current_dir(&*cwd)
        .env("XDG_STATE_HOME", &*state)
        .output()
        .expect("bun runs");
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    let stdout = work.join("stdout.jsonl");
    std::fs::write(&stdout, &ran.stdout).expect("stdout");
    let accepted = Command::new("bun")
        .arg(work.join("count/accept.ts"))
        .arg(&stdout)
        .current_dir(&*work)
        .env("PARLEY_VOUS_DIR", &checkout)
        .output()
        .expect("bun runs");
    let report = String::from_utf8_lossy(&accepted.stdout);
    assert!(
        accepted.status.success(),
        "{report}{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    assert!(
        report.contains("\"line\":{\"event\":\"result\""),
        "{report}"
    );
    assert!(report.contains("\"files\":2"), "{report}");
}

#[test]
fn the_evaluated_schema_has_the_json_documents_own_properties_and_the_enum_event_reader_checks() {
    let Some(checkout) = checkout() else { return };
    let work = workspace();
    write_runtime_config(&checkout, &work);
    let document = json_schema::documents(&catalog_of("proto.graphql"))
        .into_iter()
        .next()
        .expect("one message");
    let json = work.join("odd.schema.json");
    std::fs::write(&json, json_schema::print(&document)).expect("schema");
    let o = Command::new("bun")
        .arg(work.join("count/proto_schema.ts"))
        .arg(&json)
        .current_dir(&*work)
        .output()
        .expect("bun runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let report: serde_json::Value =
        serde_json::from_slice(&o.stdout).expect("the script prints one JSON object");
    assert_eq!(report["jsonKeys"], report["evaluatedKeys"], "{report}");
    assert!(report["jsonKeys"]
        .as_array()
        .expect("keys")
        .contains(&serde_json::json!("__proto__")));
    assert_eq!(report["protoIsOwn"], true, "{report}");
    assert_eq!(report["phaseStarted"], true, "{report}");
    assert_eq!(report["flippingOk"], true, "{report}");
    assert_eq!(report["eventReads"], 1, "{report}");
    assert_eq!(report["phaseMissing"], false, "{report}");
    assert_eq!(report["phaseOutsideEnum"]["ok"], false, "{report}");
    assert_eq!(
        report["phaseOutsideEnum"]["refusal"]["refused"], "wrong_event",
        "{report}"
    );
}

#[test]
fn an_emit_function_reads_each_declared_field_once_by_a_plain_access() {
    let Some(checkout) = checkout() else { return };
    let work = workspace();
    write_runtime_config(&checkout, &work);
    let o = Command::new("bun")
        .arg(work.join("count/emit_own.ts"))
        .current_dir(&*work)
        .output()
        .expect("bun runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let report: serde_json::Value =
        serde_json::from_slice(&o.stdout).expect("the script prints one JSON object");
    assert_eq!(report["oddKeys"], serde_json::json!(["event"]), "{report}");
    assert_eq!(report["oddPrototypeIsObject"], true, "{report}");
    assert_eq!(report["note"], "once", "{report}");
    assert_eq!(report["reads"], 1, "{report}");
    assert_eq!(report["givenProtoOwn"], true, "{report}");
    assert_eq!(report["givenProto"], "x", "{report}");
    assert_eq!(report["classFiles"], 7, "{report}");
    assert_eq!(report["customPlain"], 4, "{report}");
    assert_eq!(report["customConstructor"], 5, "{report}");
    assert_eq!(report["throwing"], 6, "{report}");
    assert_eq!(
        report["foreignOddKeys"],
        serde_json::json!(["event"]),
        "{report}"
    );
    assert_eq!(report["foreignFiles"], 2, "{report}");
    assert_eq!(report["proxyFiles"], 9, "{report}");
    // A value inherited from this realm's Object.prototype is never read; an own one is.
    assert_eq!(report["hostedNote"], false, "{report}");
    assert_eq!(report["hostedOwnNote"], "from the host", "{report}");
    assert_eq!(
        report["getOnlyThrew"], "emitCountResult: the required field `files` is missing",
        "{report}"
    );
    assert_eq!(report["undefinedThrew"], true, "{report}");
    // The writer is never called for a line that lacks a required field.
    assert_eq!(report["getOnlyCalls"], 0, "{report}");
    assert_eq!(report["undefinedCalls"], 0, "{report}");
    assert_eq!(report["nullKept"], true, "{report}");
    assert_eq!(report["accessorRuns"], 0, "{report}");
    assert_eq!(report["accessorNote"], false, "{report}");
    assert_eq!(report["equalFiles"], 7, "{report}");
    assert_eq!(report["descriptorFiles"], 7, "{report}");
    assert_eq!(
        report["protoProbe"],
        serde_json::json!(["event"]),
        "{report}"
    );
}

#[test]
fn an_optional_constant_is_the_callers_and_another_message_ref_is_filled() {
    let Some(checkout) = checkout() else { return };
    let work = workspace();
    write_runtime_config(&checkout, &work);
    let o = Command::new("bun")
        .arg(work.join("count/emit_refs.ts"))
        .current_dir(&*work)
        .output()
        .expect("bun runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let report: serde_json::Value =
        serde_json::from_slice(&o.stdout).expect("the script prints one JSON object");
    // enabled: false, no marker: the rule forbids one, and the emit function adds none.
    assert_eq!(report["offHasMarker"], false, "{report}");
    // `event` names the line: a constant `event` is filled even when the SDL marks it optional.
    assert_eq!(report["optionalEvent"], "result", "{report}");
    assert_eq!(report["enumEvent"], "b", "{report}");
    assert_eq!(report["parsedAmountType"], "bigint", "{report}");
    // The captured value is a bigint with the exact value, not a string of it.
    assert_eq!(report["bigAmountType"], "bigint", "{report}");
    assert_eq!(report["bigAmountExact"], true, "{report}");
    // An unbounded 32-bit `Int` is read as a bigint beyond 2^53 - 1 as well.
    assert_eq!(report["parsedWideType"], "bigint", "{report}");
    assert_eq!(report["bigWideType"], "bigint", "{report}");
    assert_eq!(report["bigWideExact"], true, "{report}");
    assert_eq!(report["offValid"], true, "{report}");
    // enabled: true with the marker the caller gave.
    assert_eq!(report["onMarker"], "on", "{report}");
    assert_eq!(report["onValid"], true, "{report}");
    // The other message reference is the message's own identity, filled.
    assert_eq!(
        report["identity"],
        serde_json::json!({ "id": "mark.result", "version": "1.0.0" }),
        "{report}"
    );
}

#[test]
fn results_on_both_sides_of_a_rule_pass_the_checker_through_the_real_writer() {
    let Some(checkout) = checkout() else { return };
    let work = workspace();
    write_runtime_config(&checkout, &work);
    let state = support::fresh_dir("marked-state");
    let cwd = support::fresh_dir("marked-cwd");
    let ran = Command::new("bun")
        .arg(work.join("count/run_marked.ts"))
        .current_dir(&*cwd)
        .env("XDG_STATE_HOME", &*state)
        .output()
        .expect("bun runs");
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    let stdout = work.join("marked.jsonl");
    std::fs::write(&stdout, &ran.stdout).expect("stdout");
    let o = Command::new("bun")
        .arg(work.join("count/accept_marked.ts"))
        .arg(&stdout)
        .current_dir(&*work)
        .env("PARLEY_VOUS_DIR", &checkout)
        .output()
        .expect("bun runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let report: serde_json::Value = serde_json::from_slice(&o.stdout).expect("one JSON object");
    assert_eq!(report["doctorPassed"], true, "{report}");
    let checked = report["checked"].as_array().expect("results");
    assert_eq!(checked.len(), 4, "{report}");
    // Four results, at four different positions of the sequence, on both sides of the rule.
    let seqs: std::collections::BTreeSet<u64> = checked
        .iter()
        .map(|c| c["seq"].as_u64().expect("seq"))
        .collect();
    assert_eq!(seqs.len(), 4, "{report}");
    assert!(checked
        .iter()
        .any(|c| c["enabled"] == false && c["marker"].is_null()));
    assert!(checked
        .iter()
        .any(|c| c["enabled"] == true && c["marker"] == "on"));
    assert!(checked.iter().all(|c| c["ok"] == true), "{report}");
}

#[test]
fn a_prototype_chain_that_repeats_ends_the_field_lookup() {
    let Some(checkout) = checkout() else { return };
    let work = workspace();
    write_runtime_config(&checkout, &work);
    let mut child = Command::new("bun")
        .arg(work.join("count/emit_cycle.ts"))
        .current_dir(&*work)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("bun runs");
    // A lookup that never ends is the failure: give it a deadline, then stop it.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().expect("polls") {
            break status;
        }
        if std::time::Instant::now() > deadline {
            child.kill().expect("kills");
            panic!("the field lookup did not end: a prototype that is its own prototype loops");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("output");
    assert!(status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("one JSON object");
    assert_eq!(report["entries"], true, "{report}");
    assert_eq!(report["note"], false, "{report}");
}
