//! Parley-vous's per-message versioning (spec §4.5, flyingrobots/parley#122): a released version's
//! schema never changes, and a new version is at least as big a bump as its change needs.
//!
//! Parley-vous has released nothing yet, so each test releases what it needs from the hand-written
//! schemas (`support::released`).

use std::path::{Path, PathBuf};

use wesley_parley_vous::versions::{check, Bump, Verdict};

mod support;

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn sdl() -> String {
    std::fs::read_to_string(manifest().join("tests/fixtures/parley-vous/parley-vous.graphql"))
        .expect("sdl")
}

/// The verdicts on `sdl` against a released tree of the messages `ids` names (every message when
/// it is empty).
fn verdicts_against(sdl: &str, ids: &[&str]) -> Vec<(String, Verdict)> {
    let ir = wesley_core::lower_schema_sdl(sdl).expect("lowers");
    let catalog = wesley_parley_vous::catalog(&ir).expect("valid");
    let released = support::released(ids);
    let verdicts = check(&catalog, &released).expect("reads the snapshots");
    std::fs::remove_dir_all(&released).expect("cleaned");
    verdicts
}

/// The verdict on one message, with every hand-written schema released at its own version.
fn verdict(sdl: &str, id: &str) -> Verdict {
    verdicts_against(sdl, &[])
        .into_iter()
        .find(|(i, _)| i == id)
        .map(|(_, v)| v)
        .expect("message")
}

/// Edits the `parley-vous.end` message: its version and one extra line in its body.
fn edit_end(version: &str, extra_field: &str) -> String {
    let s = sdl().replacen(
        "@parley_vous_message(id: \"parley-vous.end\", version: \"1.0.0\"",
        &format!("@parley_vous_message(id: \"parley-vous.end\", version: \"{version}\""),
        1,
    );
    let anchor = "(spec §3.3).\"\n  redacted: Boolean!\n";
    assert_eq!(s.matches(anchor).count(), 1, "the anchor is End's alone");
    s.replacen(anchor, &format!("{anchor}{extra_field}"), 1)
}

#[test]
fn parley_vous_has_released_nothing_so_every_message_is_new() {
    // Oracle: Parley-vous at 6922da5 has no schemas/released/ (PROVENANCE.md).
    let ir = wesley_core::lower_schema_sdl(&sdl()).expect("lowers");
    let catalog = wesley_parley_vous::catalog(&ir).expect("valid");
    let empty = support::fresh_dir("released-none");
    let all = check(&catalog, &empty).expect("an empty history");
    std::fs::remove_dir_all(&empty).expect("cleaned");
    assert_eq!(all.len(), 17);
    for (id, v) in all {
        assert_eq!(v, Verdict::New, "{id}");
    }
}

#[test]
fn every_message_released_as_hand_written_is_released() {
    let all = verdicts_against(&sdl(), &[]);
    assert_eq!(all.len(), 17);
    for (id, v) in all {
        assert!(id.starts_with("parley-vous."), "{id}");
        assert_eq!(v, Verdict::Released, "{id}");
    }
}

#[test]
fn the_edit_helper_applies() {
    assert_ne!(
        edit_end("1.0.0", "  x: String @parley_vous_optional\n"),
        sdl()
    );
}

#[test]
fn a_released_version_whose_schema_changed_is_refused() {
    let v = verdict(
        &edit_end("1.0.0", "  \"added\"\n  x: String @parley_vous_optional\n"),
        "parley-vous.end",
    );
    assert_eq!(v, Verdict::ChangedAfterRelease);
}

#[test]
fn a_new_required_field_needs_a_major_bump() {
    let v = verdict(&edit_end("1.1.0", "  x: String!\n"), "parley-vous.end");
    assert_eq!(
        v,
        Verdict::BumpTooSmall {
            from: "1.0.0".into(),
            needed: Bump::Major,
            given: Bump::Minor
        }
    );
    assert_eq!(
        verdict(&edit_end("2.0.0", "  x: String!\n"), "parley-vous.end"),
        Verdict::Draft {
            from: "1.0.0".into(),
            needed: Bump::Major
        }
    );
}

#[test]
fn a_new_optional_field_needs_a_minor_bump() {
    let field = "  x: String @parley_vous_optional\n";
    assert_eq!(
        verdict(&edit_end("1.0.1", field), "parley-vous.end"),
        Verdict::BumpTooSmall {
            from: "1.0.0".into(),
            needed: Bump::Minor,
            given: Bump::Patch
        }
    );
    assert_eq!(
        verdict(&edit_end("1.1.0", field), "parley-vous.end"),
        Verdict::Draft {
            from: "1.0.0".into(),
            needed: Bump::Minor
        }
    );
}

#[test]
fn a_description_edit_needs_a_patch() {
    let s = sdl().replacen(
        "\"The exit status the process is about to exit with (spec §3.4); never 3,",
        "\"The status the process is about to exit with (spec §3.4); never 3,",
        1,
    );
    assert_ne!(s, sdl(), "the edit applies");
    assert_eq!(verdict(&s, "parley-vous.end"), Verdict::ChangedAfterRelease);
    let s = s.replacen(
        "id: \"parley-vous.end\", version: \"1.0.0\"",
        "id: \"parley-vous.end\", version: \"1.0.1\"",
        1,
    );
    assert_eq!(
        verdict(&s, "parley-vous.end"),
        Verdict::Draft {
            from: "1.0.0".into(),
            needed: Bump::Patch
        }
    );
}

#[test]
fn a_version_below_the_latest_release_is_refused() {
    let s = sdl().replacen(
        "id: \"parley-vous.query\", version: \"1.0.0\"",
        "id: \"parley-vous.query\", version: \"0.9.0\"",
        1,
    );
    assert_ne!(s, sdl(), "the edit applies");
    let v = verdicts_against(&s, &["parley-vous.query"])
        .into_iter()
        .find(|(i, _)| i == "parley-vous.query")
        .map(|(_, v)| v)
        .expect("message");
    assert_eq!(
        v,
        Verdict::BelowLatestRelease {
            latest: "1.0.0".into()
        }
    );
}

#[test]
fn a_message_never_released_is_new() {
    let s = format!(
        "{}\n\"A brand new message.\"\ntype Fresh @parley_vous_message(id: \"parley-vous.fresh\", version: \"0.1.0\", title: \"parley-vous fresh\") @parley_vous_open {{\n  event: String! @parley_vous_const(string: \"fresh\")\n  _schema: SchemaRef! @parley_vous_message_ref\n}}\n",
        sdl()
    );
    assert_eq!(verdict(&s, "parley-vous.fresh"), Verdict::New);
}

/// A snapshot Parley released under its old `parley.*` ids, kept as history (see
/// `tests/fixtures/parley-c80771c/PROVENANCE.md`).
fn historical_snapshot(id: &str, version: &str) -> serde_json::Value {
    let path: PathBuf = manifest()
        .join("tests/fixtures/parley-c80771c/released")
        .join(id)
        .join(format!("{version}.schema.json"));
    serde_json::from_str(&std::fs::read_to_string(path).expect("snapshot")).expect("json")
}

#[test]
fn parleys_real_lens_and_query_1_1_0_releases_are_minor_changes_over_1_0_0() {
    // Oracle: Parley released both 1.1.0s as minor versions (added optional fields) before the
    // reinvention as Parley-vous.
    use wesley_parley_vous::versions::needed_bump;
    assert_eq!(
        needed_bump(
            &historical_snapshot("parley.lens", "1.0.0"),
            &historical_snapshot("parley.lens", "1.1.0")
        ),
        Bump::Minor
    );
    assert_eq!(
        needed_bump(
            &historical_snapshot("parley.query", "1.0.0"),
            &historical_snapshot("parley.query", "1.1.0")
        ),
        Bump::Minor
    );
}

#[test]
fn a_field_named_description_is_a_field_not_an_annotation() {
    use wesley_parley_vous::versions::needed_bump;
    let old =
        serde_json::json!({"type": "object", "properties": {"description": {"type": "string"}}});
    let new =
        serde_json::json!({"type": "object", "properties": {"description": {"type": "integer"}}});
    assert_eq!(needed_bump(&old, &new), Bump::Major);
    let described = serde_json::json!({"type": "object", "properties": {"description": {"type": "string", "description": "words"}}});
    assert_eq!(needed_bump(&old, &described), Bump::Patch);
}

#[test]
fn a_released_directory_that_does_not_exist_is_an_error_not_an_empty_history() {
    let ir = wesley_core::lower_schema_sdl(&sdl()).expect("lowers");
    let catalog = wesley_parley_vous::catalog(&ir).expect("valid");
    let r = check(
        &catalog,
        &manifest().join("tests/fixtures/parley-vous/no-such-dir"),
    );
    assert!(r.is_err());
    let r = check(
        &catalog,
        &manifest().join("tests/fixtures/parley-vous/parley-vous.graphql"),
    );
    assert!(r.is_err(), "a file is not a snapshot directory");
}

/// The verdict on `parley-vous.end` at `version`, against a release of its hand-written schema at
/// 1.0.0 whose one `"minLength": 1,` is rewritten to `replacement`.
fn end_against_respelled_snapshot(
    version: &str,
    replacement: &str,
) -> Result<Verdict, wesley_parley_vous::Error> {
    let s = sdl().replacen(
        "@parley_vous_message(id: \"parley-vous.end\", version: \"1.0.0\"",
        &format!("@parley_vous_message(id: \"parley-vous.end\", version: \"{version}\""),
        1,
    );
    let ir = wesley_core::lower_schema_sdl(&s).expect("lowers");
    let catalog = wesley_parley_vous::catalog(&ir).expect("valid");
    let released = support::released(&["parley-vous.end"]);
    let path = released.join("parley-vous.end/1.0.0.schema.json");
    let text = std::fs::read_to_string(&path).expect("snapshot");
    assert_eq!(
        text.matches("\"minLength\": 1,").count(),
        1,
        "the anchor is unique"
    );
    std::fs::write(&path, text.replacen("\"minLength\": 1,", replacement, 1)).expect("respelled");
    let verdicts = check(&catalog, &released);
    std::fs::remove_dir_all(&released).expect("cleaned");
    verdicts.map(|all| {
        all.into_iter()
            .find(|(id, _)| id == "parley-vous.end")
            .map(|(_, v)| v)
            .expect("end")
    })
}

#[test]
fn a_snapshot_that_writes_a_number_as_a_decimal_is_still_released() {
    // Oracle: spec §4.5 rule (A) at flyingrobots/parley-vous@3c69956: 1 and 1.0 are one value.
    assert_eq!(
        end_against_respelled_snapshot("1.0.0", "\"minLength\": 1.0,"),
        Ok(Verdict::Released)
    );
}

#[test]
fn a_snapshot_that_writes_a_number_with_an_exponent_is_still_released() {
    // Oracle: as above: 1 and 1e0 are one value.
    assert_eq!(
        end_against_respelled_snapshot("1.0.0", "\"minLength\": 1e0,"),
        Ok(Verdict::Released)
    );
}

#[test]
fn a_draft_needs_no_bump_for_a_number_its_snapshot_spells_differently() {
    // Oracle: as above: the spelling of a number is not part of a schema version.
    assert_eq!(
        end_against_respelled_snapshot("1.0.1", "\"minLength\": 1.0,"),
        Ok(Verdict::Draft {
            from: "1.0.0".into(),
            needed: Bump::None,
        })
    );
}

#[test]
fn a_snapshot_that_repeats_a_member_name_is_refused() {
    // Oracle: spec §4.5 at flyingrobots/parley-vous@3c69956: a schema file must not repeat a
    // member name within one object, and a file that does holds no version.
    let e = end_against_respelled_snapshot("1.0.0", "\"minLength\": 5, \"minLength\": 1,")
        .expect_err("refused")
        .to_string();
    assert!(e.contains("repeats the member name \"minLength\""), "{e}");
}
