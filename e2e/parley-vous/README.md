# Parley-vous end-to-end check

Does Parley-vous actually build with the pinned Wesley and this wesley-parley-vous? This check answers that in a hermetic Docker image, before anything is released.

## What it proves

Run against a clone of Parley-vous with the network disabled (`docker run --network none`); the first step fails if the container has any interface besides loopback or can resolve a name:

1. Parley-vous's own gate passes unchanged (`bun test`, `bun run check`, `bun run typecheck`), with the Wesley version Parley-vous pins on `PATH`.
   Next, before any generation, the generator's format names (`vocab::FORMAT_NAMES`) equal the names in that commit's `conformance/formats/cases.jsonl` (`cargo test --test format_names`), so a format Parley-vous adds is reported first, as a name only Parley-vous has. The harness keeps going, so if that format is used in the SDL, a later generation step can fail too: read the format mismatch first.
2. Parley-vous's SDL (`spec/parley-vous.graphql`), lowered by that Wesley, renders all message schemas (`schemas/*.schema.json`), each equal to Parley-vous's hand-written schema as a JSON value.
3. wesley-parley-vous's fixtures and goldens are current: the same SDL renders to the staged fixture schemas as JSON values, and to the staged model, TypeScript and Python goldens byte for byte. Step 2 compares with Parley-vous's own schemas, so a constraint or description that Parley-vous changes in both its SDL and its schemas fails here, not there.
4. Every message version is `New` (`wesley-parley-vous versions`). Parley-vous has released no schema, so it has no `schemas/released/`, and the check runs against an empty history. The step fails if `schemas/released/` appears, so that it is changed on purpose to check against the released snapshots.
5. The TypeScript module type-checks inside the `parley-vous` package (the writer and the reader) under Parley-vous's own compiler and settings; a valid use passes and every invalid use is a type error.
6. The Python module is standard-library only, imports on Python 3.9 and passes `mypy --strict`; spliced into `parley_emit.py`, the writer's own suite still passes.
7. The Rust module equals wesley-parley-vous's compiled, round-tripped golden, and wesley-parley-vous's suite passes offline.
8. With the generated schemas swapped in as the source, Parley-vous's check accepts them. Under Parley, the only refusal was the rule that a top-level schema is byte-identical to its released snapshot; with nothing released, any refusal fails this step.

## How it stays hermetic

- `stage.sh` copies every source into the build context from committed git objects in local checkouts: Parley-vous as a git bundle (its tests read its history), every other repository as a plain tree, each at a commit recorded in `MANIFEST.tsv`. No working tree is read. The generator under test is the commit of the repository that holds `stage.sh` (`GENERATOR_REF`), and the harness itself, the `Dockerfile` and `run.sh`, is copied from that commit's tree and recorded in `MANIFEST.tsv` as `harness`.
- wesley-parley-vous requires the three generic Rust crates as exact published releases (`crate = "=0.1.0-alpha.1"`). `stage.sh` first checks that each version is the version of the crate at the staged release tag, and stops if not. It then rewrites each requirement to a path dependency on the staged tree that keeps the exact version (`{ version = "=0.1.0-alpha.1", path = ... }`) and drops that package's registry source and checksum from `Cargo.lock`, so `--locked` holds, the image builds the crates from the staged tag's source and not from crates.io, and no git remote URL enters the context. `stage.sh` refuses to finish if a URL does enter: it scans every staged tree and Parley-vous's tree at the staged commit (extracted from the bundle, which grep cannot read). The one URL it allows is npm's `repository` field in a `package.json`, metadata that no step resolves; Parley-vous's two packages carry one each.
- The check builds the generic crates from the staged tag sources, while users install the crates.io files. `stage.sh` compares version strings only; that the two are the same code rests on each published crate's `.cargo_vcs_info.json`, which names the commit it was packaged from. For `0.1.0-alpha.1` that commit is the `v0.1.0-alpha.1` tag's commit in each of the three repositories (checked when the release was prepared, against the crates.io files).
- Base images are pinned by digest. Only the dependency-fetch steps of the build use the network. The build and test steps run with `--network=none`; the setup steps (the npm, npx and bunx links, the `e2e` user, the clone of Parley-vous from the staged bundle, and the final `chown`) run without it but use no network. Cargo and Bun resolve from lockfiles, and the Python patch release (3.9.25, the only interpreter the check uses) and every package in the Python 3.9 tool environment (mypy, setuptools, wheel and their dependencies) are exact versions. TypeScript is exact too (5.9.3, the version wesley-parley-vous's tests name), and so are Ajv 8.17.1 and its dependencies, which the bundle's consumer test installs with `npm ci` from its `package-lock.json`. The Rust toolchain is the one the pinned `rust` image carries, plus its `clippy` component, added in the dependency-fetch phase because the crate's suite runs `cargo clippy` offline (`tests/rust_lints.rs`); `rustup component add` takes the component for that toolchain's version and changes no pin. One fetch floats: `jq` (apt) resolves to whatever is current when the image is built; the toolchain step prints the Python and Bun versions. Every build and test step runs with `--network=none`, and the check itself runs in a container with no network, as an ordinary user (several of Parley-vous's tests prove an unwritable location is handled, which root never sees).

## Run it

### In CI

`.github/workflows/e2e.yml` runs two jobs on standard `ubuntu-latest` runners:

- `parley-vous` (blocking): runs on every pull request, on demand (`workflow_dispatch`), and from a release workflow (`workflow_call`). It verifies against the immutable `parley-vous` commit SHA recorded in `crates/wesley-parley-vous/tests/fixtures/parley-vous/PROVENANCE.md` (`stage.sh`'s default `PARLEY_REF`).
- `parley-vous-main` (non-blocking, `continue-on-error: true`): runs on pull requests and on demand (skipped on `workflow_call`) with `PARLEY_REF=origin/main` so upstream drift is surfaced early without blocking PRs or mutating the pinned fixture.

Each job:

1. Frees disk by removing the runner's preinstalled toolchains (.NET, Android, GHC, the tool cache with CodeQL, Swift, the JVMs and others) and its cached Docker images; the check runs entirely in Docker, so none of them is used. It records `df` in bytes before and after.
2. Checks out the six repositories `stage.sh` reads into one `GIT_ROOT`: this repository at the pull request's head commit (not the merge commit GitHub makes), Parley-vous's `main` with its full history, and Wesley and the four generic targets in full, so every tag and pinned revision is there. `stage.sh` then stages its default refs, the same ones as a local run.
3. Runs `stage.sh`, builds the image, and runs the check with `--network none`.
4. Writes the MANIFEST, the run time of each phase and the disk figures (bytes used before and after freeing, the peak sampled every 5 seconds while the job runs, the image's content size and `docker system df`) to the job summary, and uploads them as the `e2e-parley-vous` artifact with the MANIFEST, the stage, build and run logs, and the check's `/out` files.

A failing step of the check fails the job. Over the first five runs that built the image (2026-12-01) the runner's root filesystem, which also holds Docker's data, had 93.1 GB free before the first step and 133.8 GB after it; the job's peak was 14.9 to 15.0 GB above that freed state (`docker system df`: a 14.5 GB image and 9.6 GB of build cache), and the whole job took 8 to 9.5 minutes (82 to 233 s freeing disk, 250 to 293 s building, 68 to 92 s checking). A standard runner is enough; no paid larger runner is needed.

### Locally

```sh
e2e/parley-vous/stage.sh /tmp/wesley-parley-vous-e2e
docker build -t wesley-parley-vous-e2e /tmp/wesley-parley-vous-e2e
mkdir -p /tmp/e2e-out && chmod 777 /tmp/e2e-out
docker run --rm --network none -v /tmp/e2e-out:/out wesley-parley-vous-e2e
```

`GIT_ROOT` (default `~/git`) names the directory holding the checkouts, and `PARLEY_DIR` the Parley-vous checkout (default `$GIT_ROOT/parley-vous`, else `$GIT_ROOT/parley`). `PARLEY_REF`, `WESLEY_REF`, `GENERATOR_REF` and `TARGETS_REF` choose the commits, each as a ref or a commit id (defaults: the pinned SHA in `crates/wesley-parley-vous/tests/fixtures/parley-vous/PROVENANCE.md`, `v0.3.0-alpha.4`, `HEAD`, `v0.1.0-alpha.1`). The generic targets are staged at their first releases, the tag `v0.1.0-alpha.1` in each repository: wesley-json-schema, wesley-typescript-syntax and wesley-rust-syntax `0.1.0-alpha.1`, and wesley-python `0.1.0a1`. wesley-parley-vous requires the three Rust crates as the exact release `=0.1.0-alpha.1` (`crates/wesley-parley-vous/Cargo.toml`), and `stage.sh` records each in `MANIFEST.tsv` beside its tag and stops unless the crate's version at the tag is that release. It requires wesley-python as one published release (`python/pyproject.toml`), and `stage.sh` stops unless the staged tag's `__version__` is that release. The generated files and logs land in the mounted `/out`. A 4 GB Docker VM is enough; the image links wesley-parley-vous's test binaries two at a time for that reason. Allow about 17 GB of free Docker disk for the build; the finished image was about 8.6 GB in Docker Desktop on macOS, while `docker system df` on the CI runner counts 14.5 GB of images (see In CI); the two figures come from different tools on different Docker setups, so plan for the larger. The build uses the network only for its dependency-fetch steps, and the check itself runs with none.
