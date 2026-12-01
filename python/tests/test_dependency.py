# Copyright 2026 Captain James
# SPDX-License-Identifier: Apache-2.0
"""The package's wesley-python requirement admits the version this repository installs.

flyingrobots/wesley-parley-vous#11: `wesley-python>=0.1.0,<0.2` excluded the only published
wesley-python, 0.1.0a1, because a pre-release sorts below 0.1.0. CI did not notice: it installed a
git revision whose own version was 0.1.0. The requirement is now one exact published version, and
the development requirements install that same version from the registry.
"""

from __future__ import annotations

import re
import unittest
from importlib import metadata
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def pyproject_requirement() -> str:
    """Return the single wesley-python requirement pyproject.toml declares."""
    text = (ROOT / "pyproject.toml").read_text(encoding="utf-8")
    match = re.search(r'^dependencies = \["(wesley-python[^"]*)"\]$', text, re.MULTILINE)
    if match is None:
        msg = "pyproject.toml declares no single wesley-python dependency"
        raise AssertionError(msg)
    return match.group(1)


def dev_requirement() -> str:
    """Return the single wesley-python line requirements-dev.txt installs."""
    lines = (ROOT / "requirements-dev.txt").read_text(encoding="utf-8").splitlines()
    found = [line for line in lines if line.startswith("wesley-python")]
    if len(found) != 1:
        msg = f"requirements-dev.txt names wesley-python {len(found)} times"
        raise AssertionError(msg)
    return found[0]


class WesleyPythonRequirement(unittest.TestCase):
    def test_the_package_pins_one_exact_published_version(self) -> None:
        self.assertRegex(pyproject_requirement(), r"^wesley-python==\d+\.\d+\.\d+(a|b|rc)?\d*$")

    def test_development_installs_the_same_version_from_the_registry(self) -> None:
        self.assertEqual(dev_requirement(), pyproject_requirement())

    def test_the_pinned_version_is_the_one_installed(self) -> None:
        # The pin must name a release that exists: development installs it from the registry, so
        # a pin to an unpublished version either fails to install or disagrees with this.
        pinned = pyproject_requirement().split("==", 1)[1]
        self.assertEqual(metadata.version("wesley-python"), pinned)


if __name__ == "__main__":
    unittest.main()
