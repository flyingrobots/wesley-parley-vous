"""Uses of the payload golden module that mypy --strict must accept."""

from __future__ import annotations

from payloads import EmitOutcome, StartConfig

# A payload has no event and no _schema; an optional key may be omitted.
start: StartConfig = {"tool": "count", "retries": 3}

# An integer beyond 2^53 - 1 is an int; an optional any-value key may hold None.
wide: StartConfig = {
    "tool": "count",
    "retries": 0,
    "budget": 9007199254740993,
    "limits": [{"name": "lines", "most": 9007199254740993}],
    "context": None,
}

# A payload nests another payload.
outcome: EmitOutcome = {"outcome": "accepted", "start": start}
