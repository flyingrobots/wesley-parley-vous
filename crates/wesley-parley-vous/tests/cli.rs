//! The `wesley-parley-vous` binary, end to end on Parley-vous's real SDL.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

mod support;

fn ir_text() -> String {
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/parley-vous.graphql"),
    )
    .expect("sdl");
    serde_json::to_string(&wesley_core::lower_schema_sdl(&sdl).expect("lowers")).expect("ir")
}

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wesley-parley-vous"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("runs");
    // A command refused before it reads its input exits first, and the write then meets a closed
    // pipe; that is the child's answer, not a test failure. Any other write error is.
    match child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin.as_bytes())
    {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("writes: {e}"),
    }
    child.wait_with_output().expect("exits")
}

#[test]
fn json_schema_writes_one_file_per_message_equal_to_parleys_as_json() {
    let dir = support::fresh_dir("cli");
    let out = dir.join("schemas");
    let o = run(
        &["json-schema", "--out", out.to_str().expect("utf8")],
        &ir_text(),
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/parley-vous/schemas");
    let mut count = 0;
    for entry in std::fs::read_dir(&fixtures).expect("fixtures") {
        let name = entry.expect("entry").file_name();
        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(out.join(&name)).expect("written"))
                .expect("json");
        let expected: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(fixtures.join(&name)).expect("fixture"))
                .expect("json");
        assert_eq!(written, expected, "{name:?}");
        count += 1;
    }
    assert_eq!(count, 17);
}

#[test]
fn model_prints_the_interpreted_catalog() {
    let o = run(&["model"], &ir_text());
    assert!(o.status.success());
    let model: serde_json::Value = serde_json::from_slice(&o.stdout).expect("json");
    assert_eq!(model["messages"].as_array().map(Vec::len), Some(17));
    assert_eq!(
        model["objects"]["End"]["fields"][0]["value"],
        serde_json::json!({"kind": "const", "value": "end"})
    );
}

#[test]
fn a_vocabulary_error_exits_1_and_names_the_rule() {
    let o = run(
        &["model"],
        r#"{"version":"1.0.0","types":[{"name":"A","kind":"OBJECT","directives":{"parley_vous_bogus":true},"fields":[]}]}"#,
    );
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("unknown directive @parley_vous_bogus"));
}

#[test]
fn a_missing_out_is_a_usage_error() {
    assert_eq!(run(&["json-schema"], "").status.code(), Some(2));
}

/// A payload's schema is `<Type>.schema.json` beside the messages', and has no `$id`
/// (flyingrobots/wesley-parley-vous#35). The goldens are written with `WESLEY_UPDATE_GOLDEN=1`.
#[test]
fn json_schema_writes_one_file_per_payload_equal_to_its_golden() {
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/payloads/payloads.graphql"),
    )
    .expect("sdl");
    let ir =
        serde_json::to_string(&wesley_core::lower_schema_sdl(&sdl).expect("lowers")).expect("ir");
    let dir = support::fresh_dir("cli-payloads");
    let out = dir.join("schemas");
    let o = run(&["json-schema", "--out", out.to_str().expect("utf8")], &ir);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let mut names: Vec<String> = std::fs::read_dir(&out)
        .expect("out")
        .map(|e| e.expect("entry").file_name().into_string().expect("utf8"))
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["EmitOutcome.schema.json", "StartConfig.schema.json"]
    );
    let goldens = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/payloads");
    for name in names {
        let written = std::fs::read_to_string(out.join(&name)).expect("written");
        if std::env::var_os("WESLEY_UPDATE_GOLDEN").is_some() {
            std::fs::create_dir_all(&goldens).expect("golden directory");
            std::fs::write(goldens.join(&name), &written).expect("golden written");
        }
        let golden = std::fs::read_to_string(goldens.join(&name))
            .unwrap_or_else(|e| panic!("{name}: {e}; run with WESLEY_UPDATE_GOLDEN=1"));
        assert_eq!(written, golden, "{name}");
    }
}

/// A payload name from a raw JSON IR that is not a GraphQL name is refused before anything is
/// written, so `../` cannot carry a schema outside `--out`.
#[test]
fn json_schema_refuses_a_payload_name_that_leaves_out() {
    let ir = serde_json::json!({
        "version": "1.0.0",
        "types": [
            { "name": "../escape", "kind": "OBJECT",
              "directives": { "parley_vous_payload": true, "parley_vous_closed": true },
              "fields": [
                { "name": "x", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] }
        ]
    });
    let dir = support::fresh_dir("cli-escape");
    let out = dir.join("schemas");
    let o = run(
        &["json-schema", "--out", out.to_str().expect("utf8")],
        &ir.to_string(),
    );
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("payload \"../escape\" is not a GraphQL name"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        !dir.join("escape.schema.json").exists(),
        "written outside --out"
    );
    assert!(!out.exists(), "--out created for a refused IR");
}

#[test]
fn typescript_writes_the_golden_module() {
    let dir = support::fresh_dir("ts");
    let out = dir.join("messages.ts");
    let o = run(
        &["typescript", "--out", out.to_str().expect("utf8")],
        &ir_text(),
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let golden = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/messages.generated.ts"),
    )
    .expect("golden");
    assert_eq!(std::fs::read_to_string(&out).expect("written"), golden);
}

#[test]
fn bindings_writes_the_golden_module_for_a_tools_sdl() {
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tool/count.graphql"),
    )
    .expect("sdl");
    let ir =
        serde_json::to_string(&wesley_core::lower_schema_sdl(&sdl).expect("lowers")).expect("ir");
    let dir = support::fresh_dir("bindings");
    let out = dir.join("bindings.ts");
    let out_arg = out.to_str().expect("utf8");
    let o = run(
        &[
            "bindings",
            "--out",
            out_arg,
            "--types",
            "./messages.generated",
        ],
        &ir,
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let golden = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden/bindings/count/bindings.generated.ts"),
    )
    .expect("golden");
    assert_eq!(std::fs::read_to_string(&out).expect("written"), golden);
    // --types is the bindings' own, and bindings needs it.
    assert_eq!(
        run(&["bindings", "--out", out_arg], &ir).status.code(),
        Some(2)
    );
    assert_eq!(
        run(&["typescript", "--out", out_arg, "--types", "x"], &ir)
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn rust_writes_the_golden_module() {
    let dir = support::fresh_dir("rs");
    let out = dir.join("messages.rs");
    let o = run(&["rust", "--out", out.to_str().expect("utf8")], &ir_text());
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let golden = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/messages.rs"),
    )
    .expect("golden");
    assert_eq!(std::fs::read_to_string(&out).expect("written"), golden);
}

#[test]
fn versions_passes_parley_vous_sdl_as_released_and_fails_a_changed_release() {
    let dir = support::released(&[]);
    let released = dir.to_str().expect("utf8");
    let o = run(&["versions", "--released", released], &ir_text());
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("parley-vous.end 1.0.0: Released"));

    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/parley-vous.graphql"),
    )
    .expect("sdl")
    .replacen(
        "(spec §3.3).\"\n  redacted: Boolean!\n",
        "(spec §3.3).\"\n  redacted: Boolean!\n  x: String!\n",
        1,
    );
    let ir =
        serde_json::to_string(&wesley_core::lower_schema_sdl(&sdl).expect("lowers")).expect("ir");
    let o = run(&["versions", "--released", released], &ir);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("parley-vous.end 1.0.0: ChangedAfterRelease")
    );
}

#[test]
fn versions_finds_every_message_new_when_nothing_is_released() {
    // Oracle: Parley-vous at d482a36, the fixtures' commit, has no schemas/released/ (PROVENANCE.md).
    let dir = support::fresh_dir("released-none");
    let o = run(
        &["versions", "--released", dir.to_str().expect("utf8")],
        &ir_text(),
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert_eq!(stdout.matches(": New\n").count(), 17, "{stdout}");
}

#[test]
fn json_schema_writes_the_bundle_only_where_bundle_names() {
    // flyingrobots/wesley-parley-vous#7: the bundle is a file of its own, never in --out, which
    // holds exactly one schema per message (the e2e and Parley-vous's own check read it so).
    let dir = support::fresh_dir("bundle");
    let out = dir.join("schemas");
    let bundle = dir.join("parley-vous.schema.json");
    let o = run(
        &[
            "json-schema",
            "--out",
            out.to_str().expect("utf8"),
            "--bundle",
            bundle.to_str().expect("utf8"),
        ],
        &ir_text(),
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read_dir(&out).expect("out").count(), 17);
    let ir = serde_json::from_str(&ir_text()).expect("ir");
    let c = wesley_parley_vous::catalog(&ir).expect("valid");
    assert_eq!(
        std::fs::read_to_string(&bundle).expect("bundle written"),
        wesley_parley_vous::json_schema::print_bundle(&c)
    );
}

#[test]
fn json_schema_refuses_a_bundle_inside_out() {
    // --out holds exactly one schema per message (the e2e and Parley-vous's own check count and copy
    // it), so a bundle written there would be read as an eighteenth message. Refused before
    // anything is written, including through a path that only resolves into --out.
    let dir = support::fresh_dir("bundle-inside");
    let out = dir.join("schemas");
    std::fs::create_dir_all(out.join("sub")).expect("sub");
    for bundle in [
        out.join("parley-vous.schema.json"),
        out.join("sub/parley-vous.schema.json"),
        out.join("sub/../parley-vous.schema.json"),
    ] {
        let o = run(
            &[
                "json-schema",
                "--out",
                out.to_str().expect("utf8"),
                "--bundle",
                bundle.to_str().expect("utf8"),
            ],
            &ir_text(),
        );
        assert!(!o.status.success(), "{}", bundle.display());
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("--bundle"),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        let files: Vec<_> = std::fs::read_dir(&out)
            .expect("out")
            .map(|e| e.expect("entry").file_name())
            .collect();
        assert_eq!(
            files,
            vec![std::ffi::OsString::from("sub")],
            "nothing written"
        );
    }
}

#[test]
fn bundle_is_refused_on_every_other_command() {
    let dir = support::fresh_dir("bundle-elsewhere");
    let file = dir.join("b.json");
    let f = file.to_str().expect("utf8");
    for args in [
        vec!["typescript", "--out", f, "--bundle", f],
        vec!["rust", "--out", f, "--bundle", f],
        vec!["model", "--bundle", f],
    ] {
        let o = run(&args, &ir_text());
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("--bundle belongs to json-schema"),
            "{args:?}"
        );
        assert!(!file.exists(), "{args:?}");
    }
}

#[cfg(unix)]
#[test]
fn json_schema_refuses_a_bundle_that_only_a_symbolic_link_puts_inside_out() {
    // Through a linked directory, through a link that is the bundle path itself, and a bundle
    // path that is --out: each resolves into --out, and each is refused with nothing written.
    let dir = support::fresh_dir("bundle-links");
    let out = dir.join("schemas");
    std::fs::create_dir_all(&out).expect("out");
    std::os::unix::fs::symlink(&out, dir.join("alias")).expect("dir link");
    std::os::unix::fs::symlink(out.join("x.schema.json"), dir.join("file-link.json"))
        .expect("file link");
    for bundle in [
        dir.join("alias/parley-vous.schema.json"),
        dir.join("file-link.json"),
        out.clone(),
    ] {
        let o = run(
            &[
                "json-schema",
                "--out",
                out.to_str().expect("utf8"),
                "--bundle",
                bundle.to_str().expect("utf8"),
            ],
            &ir_text(),
        );
        assert!(!o.status.success(), "{}", bundle.display());
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("--bundle"),
            "{}",
            bundle.display()
        );
        assert_eq!(
            std::fs::read_dir(&out).expect("out").count(),
            0,
            "{}",
            bundle.display()
        );
    }
}

#[test]
fn a_refused_bundle_leaves_no_new_out_directory() {
    let dir = support::fresh_dir("bundle-no-out");
    let out = dir.join("schemas");
    let o = run(
        &[
            "json-schema",
            "--out",
            out.to_str().expect("utf8"),
            "--bundle",
            out.join("b.json").to_str().expect("utf8"),
        ],
        &ir_text(),
    );
    assert!(!o.status.success());
    assert!(!out.exists(), "--out was created for a refused run");
}
