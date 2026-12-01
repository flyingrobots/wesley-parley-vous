# Releasing

One annotated tag on `main` releases the crate to crates.io and the Python distribution to PyPI. Pushing it runs [`.github/workflows/release.yml`](.github/workflows/release.yml). Nothing is published from a laptop.

## Hold

**Do not tag until the owner answers one open question.** The schema bundle's `$id` (`https://flyingrobots.dev/parley-vous/schemas/parley-vous.schema.json`) has no version, and whether a stable Parley-vous distribution may carry such an identity is an open question about Parley-vous's release-eligibility rule. The release waits for the owner's answer. Nothing in the workflow reads that answer, so the only control is this paragraph and the two environment approvals: when you approve `crates-io` or `pypi`, you are releasing the bundle as it is. Remove this section when the owner has answered, in the pull request that records the answer.

## Before the first tag: set up GitHub and the registries (once)

The workflow names two environments. GitHub creates a missing environment on first use, with no reviewer and no tag rule, so create both **before** pushing a tag. Check what exists:

```sh
gh api repos/flyingrobots/wesley-parley-vous/environments --jq '.environments[].name'
```

1. **Environments.** Settings, Environments, New environment, once each for `crates-io` and `pypi`. In each:
   - Required reviewers: add the owner. Leave "Prevent self-review" **off**: the owner pushes the tag and also approves, and with self-review prevented the person who triggered the run could never approve it.
   - Deployment branches and tags: choose "Selected branches and tags", Add deployment branch or tag rule, Ref type "Tag", name pattern `v*`. A run from a branch is then not deployed.
2. **`crates-io` secret.** crates.io, Account Settings, API Tokens, New Token. Scopes: `publish-new` (the crate does not exist yet) and `publish-update` (re-runs and later versions). Crates: restrict it to the pattern `wesley-parley-vous`, so the token cannot publish anything else. Add it to the `crates-io` environment as the secret `CARGO_REGISTRY_TOKEN`. Revoke or narrow it after the first release if only that is wanted.
3. **PyPI pending trusted publisher.** pypi.org, Your account, Publishing, "Add a new pending publisher", GitHub tab, with exactly: PyPI project name `wesley-parley-vous`; Owner `flyingrobots`; Repository name `wesley-parley-vous`; Workflow name `release.yml`; Environment name `pypi`. The first successful upload creates the project and turns the pending publisher into an ordinary one. Until then the name is not reserved, so release soon after the publisher is added.

## Versions and tags

The crate version is in `crates/wesley-parley-vous/Cargo.toml` (`0.1.0-alpha.1`); the Python package has the PEP 440 spelling of the same version in `python/pyproject.toml` and `python/src/wesley_parley_vous/__init__.py` (`0.1.0a1`); the tag is the crate version with a `v` (`v0.1.0-alpha.1`). `-alpha.N`, `-beta.N` and `-rc.N` map to `aN`, `bN` and `rcN`. `CHANGELOG.md` has a `## [<crate version>] - <date>` section. `scripts/release.py` does the mapping, and `python/tests/test_release.py` fails when any of them disagree. The date is a convention, not a check: the pull request that prepares a release sets it to the day it merges.

A release also needs the generic Rust crates and `wesley-python` it requires, as exact published versions, to exist already.

## Prepare the release

Open a pull request that sets the versions and turns the changelog's `## Unreleased` into `## [<version>] - <date>` with an empty `## Unreleased` above it. Merge it with a merge commit once CI, including the e2e workflow, is green. The e2e workflow stages Parley-vous's `main` at the time it runs, so a Parley-vous change can turn a green run red; the release run repeats it on the tagged commit.

## Tag it

```sh
git switch main && git pull --ff-only
git tag -a v0.1.0-alpha.1 -m "wesley-parley-vous 0.1.0-alpha.1"
git push origin v0.1.0-alpha.1
```

A lightweight tag is refused. The workflow can also be started by hand (`workflow_dispatch`), but only on a tag.

## What the workflow does

1. `gate` refuses a lightweight tag, a tag that is not the checked-out commit, a tag not on `origin/main`, and a tag that does not name the versions in the manifests and a non-empty changelog section. It runs `cargo fmt`, `clippy -D warnings`, the Rust tests, `scripts/check-package.sh`, `cargo publish --dry-run`, the Python lint, type-check and tests on 3.13 and 3.9, builds the sdist and wheel, runs `scripts/check-dist` (`twine check --strict`, `LICENSE`, `NOTICE` and `py.typed` in both, no tests in the sdist, the wheel installed on 3.9 and 3.13), packages the crate once and records its SHA-256, and uploads the distributions (`dist`) and the `.crate` (`crate`) as artifacts.
2. `e2e` runs `.github/workflows/e2e.yml` on the tagged commit. Nothing is published unless it passes.
3. `crates-io` waits for approval in the `crates-io` environment. It packages the crate again without the token and requires the gate's SHA-256, publishes with `--no-verify` and the token on that step only (unless crates.io already has the version), and then requires crates.io's checksum for the version to be the gate's.
4. `pypi` waits for approval in the `pypi` environment. It asks PyPI what it has, uploads by trusted publishing only the gated files PyPI lacks, and stops before uploading anything if PyPI holds a same-name file with another digest.
5. `verify` checks that PyPI's files and crates.io's checksum are the gate's, installs `wesley-parley-vous==<version>` into fresh environments on 3.9 and 3.13 and renders the golden, then runs `cargo install wesley-parley-vous --version =<version> --locked` and runs the binary. Both installs retry while the indexes catch up.
6. `github-release` creates the GitHub release (a pre-release for a pre-release version) with the changelog section as notes and the distributions attached.

Before any publish, and before the release is created, a job refuses unless the tag on the remote still points at the commit the gate checked. The two approvals are independent and in either order.

## Approve

When `gate` and `e2e` are green, open the run, "Review deployments", and approve `crates-io` and `pypi`. Issue #8 is closed after `verify` passes, not when the pull request merges: its acceptance items are true only once the packages are published and verified.

## When something fails

**Before anything is public (`gate` or `e2e` red, or a refusal before the publish jobs).** Nothing was published. Fix the cause with a pull request to `main`; the tagged commit stays as it was and cannot pass. Then ask the owner whether to delete the unpublished tag and tag the fixed commit with the same version, or to take a new version. Do not delete or move the tag yourself, and do not re-run the workflow hoping for another result unless the failure was an outside one (a network error): "Re-run failed jobs" is for that.

**After a partial publish (one registry has the version, the other does not, or one PyPI file is up).** Use "Re-run failed jobs", never "Re-run all jobs" and never a new dispatch: a full run builds new files whose bytes can differ from those already public. The re-run reuses the gate's artifacts. `pypi` uploads only the files PyPI lacks, and `crates-io` publishes only if crates.io lacks the version, and both then check the registry against the gate's bytes. If a registry holds bytes that are not the gate's (the run says so and stops), the version cannot be completed: yank what was published, and release a new version.

**A published version is broken.** A version cannot be replaced. Yank it (`cargo yank --version <version> wesley-parley-vous`, and "Yank" on the PyPI release page), fix the problem, release a new version, and record the yank in the changelog and on the GitHub release.
