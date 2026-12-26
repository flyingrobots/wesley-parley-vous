"""Omitting a required key (``status``) must fail mypy."""

from __future__ import annotations

from messages import End

end: End = {
    "event": "end",
    "t": 1,
    "seq": 4,
    "run": "r",
    "receipt": "/r.jsonl",
    "redacted": False,
    "producer": {"tool": "count", "v": "0.1.0", "hostname": "host"},
    "_schema": {"id": "parley-vous.end", "version": "1.0.0"},
}
