"""An optional payload key is absent when unset, never null: ``None`` in ``budget`` must fail mypy."""

from __future__ import annotations

from payloads import StartConfig

start: StartConfig = {"tool": "count", "retries": 3, "budget": None}
