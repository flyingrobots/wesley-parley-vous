# Copyright 2026 Captain James
# SPDX-License-Identifier: Apache-2.0
"""Release checks: a tag names one version in the crate, the Python package and the changelog.

The release workflow runs these, and python/tests/test_release.py holds them to their contract:

    python scripts/release.py check TAG      print the crate version the tag names; exit 1 unless
                                             Cargo.toml, python/pyproject.toml and
                                             python/src/wesley_parley_vous/__init__.py declare the
                                             versions the tag maps to and CHANGELOG.md has a
                                             non-empty section for it
    python scripts/release.py python TAG     print the PEP 440 version the tag names
    python scripts/release.py notes VERSION  print that version's changelog section

A tag is the Semantic Versioning spelling with a `v` (`v0.1.0-alpha.1`); the crate takes that
version, and the Python package its PEP 440 spelling (`0.1.0a1`). Only the standard library is used,
on Python 3.9 or later, so the tests can run on every supported interpreter.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

_NUMBER = r"(?:0|[1-9][0-9]*)"
_TAG = re.compile(
    rf"v(?P<release>{_NUMBER}\.{_NUMBER}\.{_NUMBER})(?:-(?P<label>alpha|beta|rc)\.(?P<number>{_NUMBER}))?",
)
_LABELS = {"alpha": "a", "beta": "b", "rc": "rc"}
_HEADING = re.compile(r"## \[(?P<version>[^\]]+)\](?: - \d{4}-\d{2}-\d{2})?")
_LINK_DEFINITION = re.compile(r"\[[^\]]+\]: \S+")


def versions_from_tag(tag: str) -> tuple[str, str]:
    """Return the crate version and the PEP 440 version a release tag names."""
    match = _TAG.fullmatch(tag)
    if match is None:
        message = f"{tag!r} is not a release tag (vX.Y.Z, optionally -alpha.N, -beta.N or -rc.N)"
        raise ValueError(message)
    release = match.group("release")
    label = match.group("label")
    if label is None:
        return release, release
    number = match.group("number")
    return f"{release}-{label}.{number}", f"{release}{_LABELS[label]}{number}"


def _first(pattern: str, text: str, what: str) -> str:
    found = re.search(pattern, text, re.MULTILINE)
    if found is None:
        message = f"no version found in {what}"
        raise ValueError(message)
    return found.group(1)


def crate_version(text: str) -> str:
    """Return ``version`` from the ``[package]`` table of a Cargo.toml."""
    package = re.search(r"^\[package\]\n(.*?)(?=^\[|\Z)", text, re.MULTILINE | re.DOTALL)
    if package is None:
        message = "no [package] table in Cargo.toml"
        raise ValueError(message)
    return _first(r'^version = "([^"]+)"$', package.group(1), "the [package] table")


def python_version(text: str) -> str:
    """Return ``version`` from the ``[project]`` table of a pyproject.toml."""
    project = re.search(r"^\[project\]\n(.*?)(?=^\[|\Z)", text, re.MULTILINE | re.DOTALL)
    if project is None:
        message = "no [project] table in pyproject.toml"
        raise ValueError(message)
    return _first(r'^version = "([^"]+)"$', project.group(1), "the [project] table")


def module_version(text: str) -> str:
    """Return ``__version__`` from a module's source."""
    return _first(r'^__version__ = "([^"]+)"$', text, "the module")


def declared_versions(root: Path) -> tuple[str, str]:
    """Return the crate and Python versions the repository declares, or raise if its files disagree."""
    crate = crate_version((root / "crates/wesley-parley-vous/Cargo.toml").read_text(encoding="utf-8"))
    python = python_version((root / "python/pyproject.toml").read_text(encoding="utf-8"))
    module = module_version((root / "python/src/wesley_parley_vous/__init__.py").read_text(encoding="utf-8"))
    agree(
        versions_from_tag(f"v{crate}"),
        {
            "crates/wesley-parley-vous/Cargo.toml": crate,
            "python/pyproject.toml": python,
            "python/src/wesley_parley_vous/__init__.py": module,
        },
    )
    return crate, python


def agree(expected: tuple[str, str], declared: dict[str, str]) -> None:
    """Raise ``ValueError`` naming each file whose version is not the one its ecosystem expects.

    ``expected`` is the crate version and the PEP 440 version; every file but the one named
    ``Cargo.toml`` is a Python file.
    """
    crate, python = expected
    problems = []
    for name, version in declared.items():
        want = crate if name.endswith("Cargo.toml") else python
        if version != want:
            problems.append(f"{name} declares {version}, expected {want}")
    if problems:
        raise ValueError("; ".join(problems))


def changelog_section(text: str, version: str) -> str:
    """Return the body of the changelog section headed ``## [<version>]``; a missing or empty one raises."""
    lines = text.splitlines()
    start = None
    for index, line in enumerate(lines):
        match = _HEADING.fullmatch(line.rstrip())
        if match is not None and match.group("version") == version:
            start = index + 1
            break
    if start is None:
        message = f"the changelog has no '## [{version}]' section"
        raise ValueError(message)
    body: list[str] = []
    for line in lines[start:]:
        if line.startswith("## ") or _LINK_DEFINITION.fullmatch(line.rstrip()):
            break
        body.append(line)
    section = "\n".join(body).strip()
    if not section:
        message = f"the changelog section '## [{version}]' is empty"
        raise ValueError(message)
    return section


def check(root: Path, tag: str) -> str:
    """Return the crate version `tag` names, after checking the manifests and the changelog hold it."""
    crate, python = versions_from_tag(tag)
    declared_crate, declared_python = declared_versions(root)
    if (declared_crate, declared_python) != (crate, python):
        message = f"tag {tag} names {crate} ({python}), but the repository declares {declared_crate} ({declared_python})"
        raise ValueError(message)
    changelog_section((root / "CHANGELOG.md").read_text(encoding="utf-8"), crate)
    return crate


def main(argv: list[str]) -> int:
    """Run one command; print its answer, or its refusal on standard error with status 1."""
    root = Path(__file__).resolve().parent.parent
    if len(argv) != 3 or argv[1] not in {"check", "python", "notes"}:  # noqa: PLR2004
        sys.stderr.write(__doc__ or "")
        return 2
    command, argument = argv[1], argv[2]
    try:
        if command == "check":
            answer = check(root, argument)
        elif command == "python":
            answer = versions_from_tag(argument)[1]
        else:
            answer = changelog_section((root / "CHANGELOG.md").read_text(encoding="utf-8"), argument)
    except ValueError as error:
        sys.stderr.write(f"error: {error}\n")
        return 1
    sys.stdout.write(f"{answer}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
