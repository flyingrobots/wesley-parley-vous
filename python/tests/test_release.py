# Copyright 2026 Captain James
# SPDX-License-Identifier: Apache-2.0
"""One release names one version in the crate, the Python package and the changelog.

The release workflow runs ``scripts/release.py check <tag>``; these tests hold the script to its
contract and hold this repository to it: the versions agree, and the crate and the package each
carry the repository's LICENSE and NOTICE, which Apache-2.0 requires of every redistribution.
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from typing import TYPE_CHECKING

from tests.support import ROOT as PYTHON_ROOT

if TYPE_CHECKING:
    from types import ModuleType

REPO = PYTHON_ROOT.parent
CRATE = REPO / "crates" / "wesley-parley-vous"


def load_release() -> ModuleType:
    """Import ``scripts/release.py`` by path; ``scripts`` is not a package."""
    path = REPO / "scripts" / "release.py"
    spec = importlib.util.spec_from_file_location("wpv_release", path)
    if spec is None or spec.loader is None:
        msg = f"cannot load {path}"
        raise AssertionError(msg)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


release = load_release()

CHANGELOG = """# Changelog

## Unreleased

## [0.2.0-alpha.1] - 2026-12-01

### Added

- Something new.

## [0.1.0-alpha.1] - 2026-11-26

### Added

- The first release.
"""


class TagMapping(unittest.TestCase):
    def test_a_tag_names_the_crate_version_and_the_python_version(self) -> None:
        cases = {
            "v0.1.0-alpha.1": ("0.1.0-alpha.1", "0.1.0a1"),
            "v0.1.0-beta.2": ("0.1.0-beta.2", "0.1.0b2"),
            "v1.2.3-rc.0": ("1.2.3-rc.0", "1.2.3rc0"),
            "v1.2.3": ("1.2.3", "1.2.3"),
        }
        for tag, versions in cases.items():
            with self.subTest(tag=tag):
                self.assertEqual(release.versions_from_tag(tag), versions)

    def test_a_tag_that_is_not_a_release_is_refused(self) -> None:
        for tag in ("0.1.0", "v0.1", "v0.1.0a1", "v0.1.0-alpha", "v0.1.0-alpha.01", "v01.1.0", "v0.1.0-dev.1"):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                release.versions_from_tag(tag)


class ChangelogSection(unittest.TestCase):
    def test_the_section_is_the_text_under_its_heading(self) -> None:
        self.assertEqual(release.changelog_section(CHANGELOG, "0.2.0-alpha.1"), "### Added\n\n- Something new.")

    def test_the_last_section_runs_to_the_end(self) -> None:
        self.assertEqual(release.changelog_section(CHANGELOG, "0.1.0-alpha.1"), "### Added\n\n- The first release.")

    def test_a_missing_or_empty_section_is_refused(self) -> None:
        for text, version in ((CHANGELOG, "9.9.9"), (CHANGELOG, "0.1.0"), ("## [1.0.0] - 2026-12-01\n\n", "1.0.0")):
            with self.subTest(version=version), self.assertRaises(ValueError):
                release.changelog_section(text, version)


class DeclaredVersions(unittest.TestCase):
    def test_the_version_is_read_from_each_manifest(self) -> None:
        self.assertEqual(release.crate_version('[package]\nname = "x"\nversion = "1.2.3-rc.1"\n'), "1.2.3-rc.1")
        self.assertEqual(release.python_version('[project]\nname = "x"\nversion = "1.2.3rc1"\n'), "1.2.3rc1")
        self.assertEqual(release.module_version('__version__ = "1.2.3rc1"\n'), "1.2.3rc1")

    def test_a_manifest_without_a_version_is_refused(self) -> None:
        with self.assertRaises(ValueError):
            release.crate_version('[package]\nname = "x"\n')

    def test_a_mismatch_names_the_file_that_disagrees(self) -> None:
        manifests = {"Cargo.toml": "0.1.0-alpha.1", "python/pyproject.toml": "0.1.0a2", "__init__.py": "0.1.0a1"}
        with self.assertRaisesRegex(ValueError, r"python/pyproject\.toml declares 0\.1\.0a2"):
            release.agree(("0.1.0-alpha.1", "0.1.0a1"), manifests)

    def test_the_repository_declares_one_version(self) -> None:
        crate, python = release.declared_versions(REPO)
        self.assertEqual(release.versions_from_tag(f"v{crate}")[1], python)

    def test_the_repository_changelog_has_a_section_for_it(self) -> None:
        crate, _ = release.declared_versions(REPO)
        text = (REPO / "CHANGELOG.md").read_text(encoding="utf-8")
        release.changelog_section(text, crate)
        self.assertRegex(text, rf"(?m)^## \[{re.escape(crate)}\] - \d{{4}}-\d{{2}}-\d{{2}}$")

    def test_check_accepts_the_repository_tag_and_refuses_another(self) -> None:
        crate, _ = release.declared_versions(REPO)
        self.assertEqual(release.check(REPO, f"v{crate}"), crate)
        with self.assertRaises(ValueError):
            release.check(REPO, "v9.9.9")


class Redistribution(unittest.TestCase):
    def test_the_crate_and_the_package_carry_the_repository_license_and_notice(self) -> None:
        for directory in (CRATE, PYTHON_ROOT):
            for name in ("LICENSE", "NOTICE"):
                with self.subTest(directory=directory.name, file=name):
                    copy = Path(directory / name)
                    self.assertTrue(copy.is_file(), f"{copy} is missing")
                    self.assertEqual(copy.read_bytes(), (REPO / name).read_bytes())


FILES = (
    "crates/wesley-parley-vous/Cargo.toml",
    "python/pyproject.toml",
    "python/src/wesley_parley_vous/__init__.py",
    "CHANGELOG.md",
)


class Copy:
    """A scratch copy of the files the release checks read, with the real script, edited per test."""

    def __init__(self, test: unittest.TestCase) -> None:
        """Copy the files into a temporary directory the test removes when it ends."""
        directory = tempfile.TemporaryDirectory()
        test.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        for name in (*FILES, "scripts/release.py"):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / name, self.root / name)

    def edit(self, name: str, old: str, new: str) -> None:
        path = self.root / name
        text = path.read_text(encoding="utf-8")
        if old not in text:
            msg = f"{old!r} is not in {name}"
            raise AssertionError(msg)
        path.write_text(text.replace(old, new), encoding="utf-8")

    def run(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(  # noqa: S603 - the interpreter and a script of this repository
            [sys.executable, str(self.root / "scripts" / "release.py"), *args],
            capture_output=True,
            text=True,
            check=False,
        )


CRATE_VERSION, PYTHON_VERSION = release.declared_versions(REPO)
"""The versions the repository declares now: these tests hold to the files as they are, whatever release is next."""
TAG = f"v{CRATE_VERSION}"
OTHER = "9.9.9"


class GateRefusals(unittest.TestCase):
    """What the gate relies on: a disagreement is refused by `check`, and the command line says so."""

    def test_a_module_version_that_disagrees_is_refused(self) -> None:
        copy = Copy(self)
        copy.edit("python/src/wesley_parley_vous/__init__.py", f'"{PYTHON_VERSION}"', '"9.9.9"')
        with self.assertRaisesRegex(ValueError, r"__init__\.py declares 9\.9\.9"):
            release.check(copy.root, TAG)

    def test_a_pyproject_version_that_disagrees_is_refused(self) -> None:
        copy = Copy(self)
        copy.edit("python/pyproject.toml", f'version = "{PYTHON_VERSION}"', 'version = "9.9.9"')
        with self.assertRaisesRegex(ValueError, r"pyproject\.toml declares 9\.9\.9"):
            release.check(copy.root, TAG)

    def test_a_cargo_version_that_disagrees_is_refused(self) -> None:
        copy = Copy(self)
        copy.edit("crates/wesley-parley-vous/Cargo.toml", f'version = "{CRATE_VERSION}"', f'version = "{OTHER}"')
        with self.assertRaises(ValueError):
            release.check(copy.root, TAG)

    def test_a_tag_for_another_version_is_refused(self) -> None:
        with self.assertRaisesRegex(ValueError, f"names {OTHER}"):
            release.check(Copy(self).root, f"v{OTHER}")

    def test_a_missing_changelog_section_is_refused_by_check(self) -> None:
        copy = Copy(self)
        copy.edit("CHANGELOG.md", f"## [{CRATE_VERSION}]", "## [9.9.8]")
        with self.assertRaisesRegex(ValueError, f"no '## \\[{re.escape(CRATE_VERSION)}\\]' section"):
            release.check(copy.root, TAG)


class CommandLine(unittest.TestCase):
    """The workflow reads `check`'s exit status and standard output (`version=$(... check TAG)`)."""

    def test_check_prints_the_crate_version_and_exits_zero(self) -> None:
        done = Copy(self).run("check", TAG)
        self.assertEqual((done.returncode, done.stdout, done.stderr), (0, f"{CRATE_VERSION}\n", ""))

    def test_check_refuses_with_status_one_and_nothing_on_standard_output(self) -> None:
        done = Copy(self).run("check", f"v{OTHER}")
        self.assertEqual((done.returncode, done.stdout), (1, ""))
        self.assertIn("error:", done.stderr)

    def test_python_prints_the_pep_440_version(self) -> None:
        done = Copy(self).run("python", TAG)
        self.assertEqual((done.returncode, done.stdout), (0, f"{PYTHON_VERSION}\n"))

    def test_notes_prints_the_section_of_the_version_asked_for(self) -> None:
        copy = Copy(self)
        # Before this release's section, not after Unreleased: what Unreleased holds is not part of it.
        copy.edit(
            "CHANGELOG.md",
            f"## [{CRATE_VERSION}]",
            f"## [0.2.0] - 2026-12-02\n\nOnly the second.\n\n## [{CRATE_VERSION}]",
        )
        done = copy.run("notes", "0.2.0")
        self.assertEqual((done.returncode, done.stdout), (0, "Only the second.\n"))
        self.assertTrue(copy.run("notes", CRATE_VERSION).stdout.strip())

    def test_an_unknown_command_is_a_usage_error(self) -> None:
        self.assertEqual(Copy(self).run("publish", "x").returncode, 2)


def sha256(data: bytes) -> str:
    """Return the hex SHA-256 of ``data``."""
    return hashlib.sha256(data).hexdigest()


class UploadPlan(unittest.TestCase):
    """A PyPI upload is planned per file, so a re-run cannot mix two builds under one version."""

    def test_a_version_pypi_lacks_uploads_every_file(self) -> None:
        self.assertEqual(release.files_to_upload({"a.whl": "1", "a.tar.gz": "2"}, {}), ["a.tar.gz", "a.whl"])

    def test_files_pypi_has_with_the_same_digest_are_not_uploaded_again(self) -> None:
        built = {"a.whl": "1", "a.tar.gz": "2"}
        self.assertEqual(release.files_to_upload(built, dict(built)), [])

    def test_a_partial_upload_is_completed_with_the_missing_file(self) -> None:
        self.assertEqual(release.files_to_upload({"a.whl": "1", "a.tar.gz": "2"}, {"a.whl": "1"}), ["a.tar.gz"])

    def test_a_file_with_another_digest_stops_the_release(self) -> None:
        with self.assertRaisesRegex(ValueError, "a.whl with SHA-256 9"):
            release.files_to_upload({"a.whl": "1"}, {"a.whl": "9"})

    def test_a_file_this_build_did_not_make_stops_the_release(self) -> None:
        with self.assertRaisesRegex(ValueError, "did not make: b.whl"):
            release.files_to_upload({"a.whl": "1"}, {"b.whl": "1"})

    def test_digests_are_read_from_the_pypi_answer(self) -> None:
        answer = {"urls": [{"filename": "a.whl", "digests": {"sha256": "1"}}]}
        self.assertEqual(release.published_digests(answer), {"a.whl": "1"})

    def test_an_answer_without_files_is_refused(self) -> None:
        answers: list[object] = [{}, {"urls": "x"}, {"urls": [{"filename": "a.whl"}]}, []]
        for answer in answers:
            with self.subTest(answer=answer), self.assertRaises(ValueError):
                release.published_digests(answer)

    def test_the_command_line_lists_the_missing_file_and_refuses_a_different_one(self) -> None:
        copy = Copy(self)
        dist = copy.root / "dist"
        dist.mkdir()
        (dist / "a.whl").write_bytes(b"wheel")
        (dist / "a.tar.gz").write_bytes(b"sdist")
        answer = copy.root / "pypi.json"
        answer.write_text(json.dumps({"urls": [{"filename": "a.whl", "digests": {"sha256": sha256(b"wheel")}}]}))
        done = copy.run("upload-plan", str(dist), str(answer))
        self.assertEqual((done.returncode, done.stdout), (0, "a.tar.gz\n"))
        nothing = copy.run("upload-plan", str(dist))
        self.assertEqual((nothing.returncode, nothing.stdout), (0, "a.tar.gz\na.whl\n"))
        answer.write_text(json.dumps({"urls": [{"filename": "a.whl", "digests": {"sha256": sha256(b"other")}}]}))
        refused = copy.run("upload-plan", str(dist), str(answer))
        self.assertEqual((refused.returncode, refused.stdout), (1, ""))


if __name__ == "__main__":
    unittest.main()
