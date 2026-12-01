# Releasing

One annotated tag on `main` releases the crate to crates.io and the Python distribution to PyPI. Pushing it runs [`.github/workflows/release.yml`](.github/workflows/release.yml). Nothing is published from a laptop.

## Versions and tags

The crate version is in `crates/wesley-parley-vous/Cargo.toml` (`0.1.0-alpha.1`); the Python package has the PEP 440 spelling of the same version in `python/pyproject.toml` and `python/src/wesley_parley_vous/__init__.py` (`0.1.0a1`); the tag is the crate version with a `v` (`v0.1.0-alpha.1`). `-alpha.N`, `-beta.N` and `-rc.N` map to `aN`, `bN` and `rcN`. `CHANGELOG.md` has a `## [<crate version>] - <date>` section. `scripts/release.py` does the mapping, and `python/tests/test_release.py` fails when any of them disagree.

## Prepare the release

Open a pull request that sets the versions and turns the changelog's `## Unreleased` into `## [<version>] - <date>` with an empty `## Unreleased` above it. Set the date to the day the pull request merges. Merge it with a merge commit once CI, including the e2e workflow, is green. The three generic Rust crates and `wesley-python` are required as exact published versions, so a release of this repository needs those releases to exist first.

## Tag it

```sh
git switch main && git pull --ff-only
git tag -a v0.1.0-alpha.1 -m "wesley-parley-vous 0.1.0-alpha.1"
git push origin v0.1.0-alpha.1
```

A lightweight tag is refused. The workflow can also be started by hand (`workflow_dispatch`), but only on a tag.

## What the workflow does

1. `gate` refuses a lightweight tag, a tag that is not the checked-out commit, a tag not on `origin/main`, and a tag that does not name the versions in the manifests and a non-empty changelog section. It runs `cargo fmt`, `clippy -D warnings`, the Rust tests, `scripts/check-package.sh`, `cargo publish --dry-run`, the Python lint, type-check and tests on 3.13 and 3.9, builds the sdist and wheel, runs `scripts/check-dist` (`twine check --strict`, `LICENSE`, `NOTICE` and `py.typed` in both, the wheel installed on 3.9 and 3.13), and uploads the distributions as the `dist` artifact.
2. `e2e` calls `.github/workflows/e2e.yml` on the tagged commit. Nothing is published unless it passes.
3. `crates-io` waits for approval in the `crates-io` environment, then publishes the crate with `CARGO_REGISTRY_TOKEN`, unless crates.io already has the version.
4. `pypi` waits for approval in the `pypi` environment, then uploads the gated distributions by trusted publishing (existing files are skipped).
5. `verify` checks that PyPI's files have the same SHA-256 digests as the `dist` artifact, installs `wesley-parley-vous==<version>` into fresh environments on 3.9 and 3.13 and renders the golden, then runs `cargo install wesley-parley-vous --version =<version> --locked` and runs the binary. Both installs retry while the indexes catch up.
6. `github-release` creates the GitHub release (a pre-release for a pre-release version) with the changelog section as notes and the distributions attached.

Before any publish, and before the release is created, a job refuses unless the tag on the remote still points at the commit the gate checked. A pushed tag is never moved; a mistake gets a new version. After a failure, use "Re-run failed jobs": the re-run reuses the gate's artifact.

## One-time setup (owner)

- Repository environments `crates-io` (required reviewer: the owner; secret `CARGO_REGISTRY_TOKEN`) and `pypi` (required reviewer: the owner), both admitting only tags matching `v*`.
- A pending trusted publisher on PyPI for the project `wesley-parley-vous`: owner `flyingrobots`, repository `wesley-parley-vous`, workflow `release.yml`, environment `pypi`.

## Yanking

A published version cannot be replaced. Yank it (`cargo yank`, or "Yank" on the PyPI release page), fix the problem, release a new version, and record the yank in the changelog and the GitHub release.
