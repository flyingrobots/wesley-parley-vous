# Copyright 2026 Captain James
# SPDX-License-Identifier: Apache-2.0
"""One release names one version in the crate, the Python package and the changelog.

The release workflow runs ``scripts/release.py check <tag>``; these tests hold the script to its
contract and hold this repository to it: the versions agree, and the crate and the package each
carry the repository's LICENSE and NOTICE, which Apache-2.0 requires of every redistribution.
"""

from __future__ import annotations

import importlib.util
import re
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


if __name__ == "__main__":
    unittest.main()
