# Copyright 2026 Captain James
# SPDX-License-Identifier: Apache-2.0
"""wesley-parley-vous's Python bindings: Parley-vous's message types as standard-library ``TypedDict`` classes.

The Rust crate interprets Parley-vous's vocabulary once into a model and prints it with
``wesley-parley-vous model``. :mod:`wesley_parley_vous.render` reads that model and builds a module through
wesley-python's syntax API; :mod:`wesley_parley_vous.cli` is its command line.
"""

from __future__ import annotations

__version__ = "0.1.0a2"
