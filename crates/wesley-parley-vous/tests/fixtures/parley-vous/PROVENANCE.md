# Provenance

`parley-vous.graphql` and `schemas/parley-vous.*.schema.json` are copied unchanged from [flyingrobots/parley-vous](https://github.com/flyingrobots/parley-vous) at commit `d482a36db51d1e3bd7a3a8b549b86c8d74b08c67` (`spec/parley-vous.graphql` and `schemas/`). At that commit Parley-vous's SDL is the source and the JSON Schemas are generated from it by this target; the tests hold this target's output to them as JSON values (rule (A) of flyingrobots/parley-vous#116).

Parley-vous has released no message schema at that commit: it has no `schemas/released/` directory, because the snapshots released under the old `parley.*` ids were deleted when Parley became Parley-vous (flyingrobots/parley-vous#210). So there is no released fixture tree here. The version check's tests build the released snapshots they need in a temporary directory.

Digests (SHA-256), to check a refresh against the commit:

- `parley-vous.graphql`: `b359049fdef173290c6065b1cded45932a699c82a6032cb7f30ea40b0daa7484`
- the 17 `schemas/parley-vous.*.schema.json` files, as the SHA-256 of `shasum -a 256 schemas/*.schema.json` run in this directory: `19e8bb1a2a52b946c820acd13246da3f43c4862056fe7a52c2a7abc6861aac8e`

The commit is Parley-vous's merge of flyingrobots/parley-vous#257. The golden files under `tests/golden/` and `python/tests/golden/` are regenerated from this SDL (`WESLEY_UPDATE_GOLDEN=1`).
