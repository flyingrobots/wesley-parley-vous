"""A wrong ``event`` literal must fail mypy."""

from __future__ import annotations

from messages import End

end: End = {
    "event": "run",
    "t": 1,
    "seq": 4,
    "run": "r",
    "status": 0,
    "receipt": "/r.jsonl",
    "redacted": False,
    "producer": {"tool": "count", "v": "0.1.0", "hostname": "host"},
    "_schema": {"id": "parley-vous.end", "version": "1.0.0"},
}
