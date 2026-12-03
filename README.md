# wesley-parley-vous

A [Wesley](https://github.com/flyingrobots/wesley) target that renders, from a tool's Parley-vous SDL, each message's JSON Schema and the message types in TypeScript, Rust and Python. Each message's `_schema` identity is a literal type in TypeScript and Python, and a pair of `SCHEMA_ID` and `SCHEMA_VERSION` constants in Rust. It does not generate emit or read functions.

Wesley compiles GraphQL SDL into an intermediate representation (IR), and does nothing else: it attaches no meaning to any directive and runs no targets. Every output language is its own repository, a standalone program and library that reads the IR (`wesley schema lower --json`). This one owns **Parley-vous's vocabulary**: the `@parley_vous_*` directives Parley-vous declares in its own SDL mean something here and nowhere else. It renders through the generic targets ([wesley-json-schema](https://github.com/flyingrobots/wesley-json-schema), [wesley-rust](https://github.com/flyingrobots/wesley-rust), [wesley-typescript](https://github.com/flyingrobots/wesley-typescript), [wesley-python](https://github.com/flyingrobots/wesley-python)). The decisions are recorded in flyingrobots/parley#116 and flyingrobots/wesley#882.

## Status

The MVP exists in `crates/wesley-parley-vous` and `python/`:

- **`vocab`** interprets the `@parley_vous_*` directives of a Parley-vous SDL (as lowered by Wesley) into a **`model::Catalog`**: every message, object, field, constraint and cross-field rule, checked. It refuses what it cannot render faithfully and names the type, field and directive. It is a port of Parley's own derivation (flyingrobots/parley `scripts/sdl-to-json-schema.ts` at `c80771c`, before Parley became Parley-vous), with its refusal tests. The old `@parley_*` names are unknown directives.
- **No regular expression, and seven formats.** `@parley_vous_format(name: String!)` takes exactly `json-pointer`, `parley-vous-sha256`, `parley-vous-code`, `parley-vous-startup-code`, `parley-vous-semver`, `parley-vous-absolute-path` or `parley-vous-relative-path`, and any other name is a vocabulary error. It renders as JSON Schema `"format": "<name>"`. `@parley_vous_pattern` is gone: it is refused with an error that names `@parley_vous_format`, since Parley-vous allows no regular expression anywhere. A format adds no type constraint: in Rust, TypeScript and Python the field stays a string, and the Parley-vous core checks the format. **Schema-only consumers:** the generated JSON Schema carries the `format` names, which a validator that does not know them either ignores (the JSON Schema default for an annotation) or refuses. Ajv enables `validateFormats` and strict mode by default, so compiling a generated schema with an unregistered Parley-vous format fails at compile time. To enforce the formats, register implementations of the seven names, defined in Parley-vous spec §4.7, with `ajv.addFormat` before compiling (or the equivalent in another validator); `validateFormats: false` turns off every format check, Parley-vous's included; or validate through the Parley-vous core. A `@parley_vous_when` literal on a formatted field is not checked against the format here either.
- **`json_schema`** renders each message's schema from the model, with its `$id` at `https://flyingrobots.dev/parley-vous/schemas/<id>/<version>`, and prints it with [wesley-json-schema](https://github.com/flyingrobots/wesley-json-schema)'s canonical printer. `json_schema::bundle` embeds every message's schema, unchanged, under `$defs` by message id in one 2020-12 document with no `$id` of its own; each message stays its own resource, so a validator given the bundle resolves a message by its `$id`.
- **`typescript`** renders Parley-vous's message types (flyingrobots/parley#120) through [wesley-typescript](https://github.com/flyingrobots/wesley-typescript)'s swc syntax tree: one interface per message and object, optional fields as `field?: T`, literal `event` and `_schema` types, string-literal unions for enums, and `Line`, the union of every message discriminated by `event`. The golden module is type-checked by `tsc --strict`, and a missing required field, a wrong `event` and a `null` optional are each proven type errors.
- **`rust`** renders Parley-vous's message types in Rust (flyingrobots/parley#123) as a `syn` tree printed through [wesley-rust](https://github.com/flyingrobots/wesley-rust)'s `prettyplease` printer: serde structs and enums with fully qualified standard paths; optional fields absent when `None`, never `null`, and on read an absent property is `None` while an explicit `null` is refused with an error naming the field, unless the schema allows `null` (an optional field holding any JSON value); open objects keep unknown fields in a flattened `extra` map; closed ones refuse them; `SCHEMA_ID` and `SCHEMA_VERSION` per message. The golden module is compiled into the test suite, and real lines captured from `parley-emit`, their `_schema` identities renamed to `parley-vous.*`, round-trip through it to the same JSON value.
- **The Python bindings** (`python/`, the distribution `wesley-parley-vous` and the package `wesley_parley_vous`, Python 3.9 or later) read the model `wesley-parley-vous model` prints and render Parley-vous's message types (flyingrobots/parley#121) through [wesley-python](https://github.com/flyingrobots/wesley-python)'s syntax API, printed by `ast.unparse`: an alias of a `Literal` union per enum, a `TypedDict` per object, a per-message `<Object>SchemaRef` whose `id` and `version` are the message's literal identity, a `TypedDict` per message whose optional keys are absent when unset (never `None`, and without `typing.NotRequired`), and `Line`, the union of every message. Keys that are Python keywords (`from`, `in`) are typed. The output imports nothing outside the standard library. `python -m wesley_parley_vous python [--model FILE] [--out FILE]` (or `wesley-parley-vous-python python [--model FILE] [--out FILE]`) reads the model from standard input by default; an unreadable or malformed model is an error on standard error with exit status 1. The golden module, rendered from the Rust crate's golden model, is compiled, imported and type-checked by `mypy --strict --python-version 3.9`, and a missing required key, a wrong `event` and a `None` optional are each proven type errors.
- **`versions`** checks every message against Parley-vous's released snapshots (spec §4.5, flyingrobots/parley#122), a `schemas/released/<id>/<version>.schema.json` tree: a released version must render to the same JSON value as its snapshot, which is [spec §4.5 rule (A)](https://github.com/flyingrobots/parley-vous/blob/3c6995696ac0f2de72515b07aa19c5eaec4bed86/spec/parley-vous-v0.3.md#45-compatibility) (flyingrobots/parley-vous#247): numbers are compared by the mathematical value their text states (`1`, `1.0` and `1e0` are one value; `9007199254740992` and `9007199254740993` are two), member order and string escapes are not part of the value, and a snapshot that repeats a member name within one object is refused. The comparison is that rule, applied by the crate's own exact reader rather than through `f64`. An unreleased version must be at least the bump its change needs over the latest release: patch for descriptions, minor for new optional fields, major for anything else. A version below the latest release is refused, and a message with no release is new. Parley-vous has released no message schema yet, so every message is new; the tests release Parley-vous's schemas (the fixtures) into a temporary tree to exercise the rules. The command refuses a missing directory rather than read it as an empty history, and Parley-vous has no `schemas/released/` yet. Until its first release, pass an empty directory of your own: `released="$(mktemp -d)"`, then `wesley schema lower --schema spec/parley-vous.graphql --json | wesley-parley-vous versions --released "$released"`. Do not create `schemas/released/` in Parley-vous to satisfy it: that directory is Parley-vous's release state. Parley's own per-type hash in Wesley (flyingrobots/wesley#859) is not needed: the rule is Parley-vous's, checked on Parley-vous's schemas.
- **The `wesley-parley-vous` binary**: `json-schema --out DIR` writes `<id>.schema.json` per message, and with `--bundle FILE` also the bundle, to its own file (a `FILE` that leads into `DIR`, which holds exactly one schema per message, is refused before anything is written, symbolic links and `..` resolved, a dangling link to where it would write); `typescript --out FILE` writes the TypeScript module; `rust --out FILE` the Rust module; `versions --released DIR` the version check (exit 1 on a failure); `model` prints the interpreted model as JSON, for renderers in other languages.

```sh
wesley schema lower --schema spec/parley-vous.graphql --json | wesley-parley-vous json-schema --out schemas/
wesley schema lower --schema spec/parley-vous.graphql --json | wesley-parley-vous json-schema --out schemas/ --bundle parley-vous.schema.json
```

**Using the bundle.** Register the whole bundle with a JSON Schema 2020-12 validator, then validate each line against the message its `_schema` names, by that message's `$id` (`https://flyingrobots.dev/parley-vous/schemas/<id>/<version>`). The tests do this with Rust's `jsonschema` crate (a wrapper `{"$ref": "<message $id>", "$defs": {"bundle": <bundle>}}`); in Ajv it is `Ajv2020`'s `addSchema(bundle, "bundle")` (the bundle has no `$id` to key it by) then `getSchema("<message $id>")` (the default `Ajv` class is draft-07 and refuses the bundle). Do not validate a line against the bundle itself: its root holds only the dialect, prose and `$defs`, so it accepts anything. The bundle resolves every message offline, before Parley-vous serves its schemas at their `$id`s.

**What the bundle is.** Packaging: a derived file, regenerated whenever any message changes. It has no version and no `$id` of its own and is not a released schema; the messages' versioned `$id`s are its only identities, and nothing in it is a `$ref` or a relative `$id`, so nothing needs a root as a base URI (tests check this, and that Rust's `jsonschema` and Ajv2020 resolve all 17 messages without one). Each message inside keeps its own `$id` and version, and those are what Parley-vous's release rules govern. Whether and where Parley-vous publishes the bundle is Parley-vous's decision (flyingrobots/parley-vous#215): it pins a published bundle to its schema snapshot in its release manifest. If a consumer ever needs a canonical root `$id`, it is versioned with that schema snapshot, never with this generator.

**Parley-vous's real SDL (at `53e4bb3`), lowered by the published Wesley 0.3.0-alpha.4, reproduces all 17 of Parley-vous's message schemas as JSON values** (the test fails naming each difference as a JSON Pointer). That is the condition flyingrobots/parley#119 needs to make the SDL the source. With the TypeScript, Rust and Python bindings and the version check, every output Parley-vous's plan asks for (flyingrobots/parley#119 to #123) is generated here. The fixtures and where they come from are in `crates/wesley-parley-vous/tests/fixtures/parley-vous/PROVENANCE.md`.

## Install

This is a pre-release, so each install names its version exactly. The binary, from crates.io (it builds with the Rust toolchain, 1.85 or later):

```sh
cargo install wesley-parley-vous --version =0.1.0-alpha.2 --locked
```

The Python renderer, from PyPI (Python 3.9 or later; it installs the published wesley-python `0.1.0a1`, which it requires exactly). It reads the model the binary prints, so it needs the binary as well:

```sh
pip install wesley-parley-vous==0.1.0a2
```

The IR the binary reads comes from Wesley (`cargo install wesley-cli --version =0.3.0-alpha.4 --locked` installs its `wesley` command): `wesley schema lower --schema spec/parley-vous.graphql --json`.

To work on it, build from a checkout of this repository: `cargo install --path crates/wesley-parley-vous --locked` for the binary, and `pip install -r python/requirements-dev.txt ./python` for the Python renderer with the development tools, ruff and mypy, as CI does.

## Where it comes from

Parley-vous ([flyingrobots/parley-vous](https://github.com/flyingrobots/parley-vous), formerly Parley) is a specification of JSON Lines messages for agent-facing command-line tools. A tool author today writes each result message's JSON Schema by hand and repeats its id and version as strings, and the emitted payload is untyped. This target generates those from the tool's SDL, and enforces Parley-vous's per-message versioning (spec §4.5) against the released snapshots. Parley-vous stays the definition of the protocol: this target conforms to the spec and never defines it.

## End-to-end check

[`e2e/parley-vous`](e2e/parley-vous/README.md) builds Parley-vous with the pinned Wesley and this target in a Docker image and proves Parley-vous's gate, its 17 schemas, its version check and its TypeScript, Python and Rust bindings. Only the image's dependency-fetch steps use the network; the generation and every check run with `--network none`. Run it before every release.

## How it generates code

The output is built as a syntax tree of the target language and printed by that language's printer. There is no string templating and no regex anywhere in the generator.

| Concern | Choice |
| --- | --- |
| Written in | Rust (stable), plus a Python module for the Python bindings |
| Syntax tree | each language's, through the generic targets: `serde_json` values (wesley-json-schema), `syn` (wesley-rust), `swc_ecma_ast` (wesley-typescript), stdlib `ast` (wesley-python) |
| Printer | each language's own: canonical `serde_json`, `prettyplease`, `swc_ecma_codegen`, `ast.unparse` |
| Checked by | each language's toolchain on its golden module (`rustc`, through the test suite that includes it; `tsc --strict`; `py_compile` and `mypy --strict`), Parley-vous's 17 schemas (generated from its SDL since flyingrobots/parley-vous#119) reproduced as JSON values, and the [end-to-end check](e2e/parley-vous/README.md), in which Parley-vous's own gate and check accept the generated schemas |

Rules every change keeps:

- **No code as strings.** A generated identifier, literal or comment enters the output as a node of the tree, never by concatenating source text. Escaping is the printer's job.
- **Golden output is checked by the real toolchain.** Every golden module is compiled or type-checked in CI by the toolchain named above, not only compared byte for byte.
- **Deterministic to the byte.** The same IR and options give the same bytes on every machine. Every golden is compared to fresh output byte for byte, and CI runs the Python command twice and compares.
- **The IR is the only input.** The target reads the published IR (flyingrobots/wesley#881) and never depends on Wesley's internals.

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
