# Provenance

`released/<id>/<version>.schema.json` are four of the snapshots Parley released under its old `parley.*` ids, copied unchanged from [flyingrobots/parley](https://github.com/flyingrobots/parley) (now flyingrobots/parley-vous) at commit `c80771c` (`schemas/released/`).

They are history, not Parley-vous's releases: every `parley.*` snapshot was deleted when Parley became Parley-vous (flyingrobots/parley-vous#210), and Parley-vous has released nothing since. They are kept because they are a real pair of minor releases (`parley.lens` and `parley.query`, 1.0.0 to 1.1.0, each adding optional fields), which the version check's bump classification is tested against. The other fifteen snapshots copied at `c80771c` tested only that Parley's SDL matched its own releases, which has no Parley-vous counterpart, and were removed.
