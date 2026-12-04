# Provenance

`parley-vous.graphql` and `schemas/parley-vous.*.schema.json` are copied unchanged from [flyingrobots/parley-vous](https://github.com/flyingrobots/parley-vous) at commit `17f1c186791a4754701eb221cd06a6fa2dd504da` (`spec/parley-vous.graphql` and `schemas/`). At that commit Parley-vous's SDL is the source and the JSON Schemas are generated from it by this target; the tests hold this target's output to them as JSON values (rule (A) of flyingrobots/parley-vous#116).

Parley-vous has released no message schema at that commit: it has no `schemas/released/` directory, because the snapshots released under the old `parley.*` ids were deleted when Parley became Parley-vous (flyingrobots/parley-vous#210). So there is no released fixture tree here. The version check's tests build the released snapshots they need in a temporary directory.

Digests (SHA-256), to check a refresh against the commit:

- `parley-vous.graphql`: `e2d2ef79e737a08743296f9fc92cb605a229197395ed574f95974a7b5f7b3be9`
- the 17 `schemas/parley-vous.*.schema.json` files, as the SHA-256 of `shasum -a 256 schemas/*.schema.json` run in this directory: `e9562f0163e710865608a513a4ba0635167a395c6c9b3ec79f63429a928c9fa1`

The commit is Parley-vous's merge of flyingrobots/parley-vous#336 (#329, `end.redacted` fails closed). Its SDL uses `@parley_vous_format` only and no pattern directive (flyingrobots/parley-vous#267). The golden files under `tests/golden/` and `python/tests/golden/` are regenerated from this SDL (`WESLEY_UPDATE_GOLDEN=1`).

`conformance/formats/cases.jsonl` is copied unchanged from Parley-vous at `7e597408f154ccba38c13969145e195d734bc406` (the file was last changed at `e9b03925a47c9ff418973afc50dadf050dcc2d34`), SHA-256 `7b6edd550aa065179e045980776979c5927f803dd5ec352b5bb4a7fa595c8d85`, 152 lines. Only its `format` names are read, by `tests/format_names.rs`, which holds them equal to `vocab::FORMAT_NAMES`. Unlike the SDL and the schemas, this copy is not refreshed with them: the e2e check compares the names with the Parley-vous checkout it builds, so a change in Parley-vous shows there first.
