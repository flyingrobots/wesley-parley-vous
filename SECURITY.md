# Security

## Reporting a vulnerability

Email <security@flyingrobots.dev>. Please do not open a public issue for a vulnerability.

Include what you found, how to reproduce it, the version or commit, and what an attacker could do with it. You will get an acknowledgement, and a fix or a decision will be coordinated with you before anything is made public.

## Supported versions

wesley-parley-vous is pre-1.0. Security fixes are made on `main` and released as the next version. Older versions are not patched.

## What the target does with its input

Wesley runs no targets: the `wesley-parley-vous` binary is a standalone program that reads one IR document (the output of `wesley schema lower --json`, from `--ir` or standard input) and writes the generated files itself. `json-schema` creates the `--out` directory and writes one `<id>.schema.json` in it per message, each name taken from a message id that the vocabulary check keeps to one path component of letters, digits, `.`, `_` and `-` that does not start with `.`. `typescript` and `rust` write the one file named by `--out`. `versions` reads `<id>/<version>.schema.json` under `--released` and writes nothing; every version is checked as `MAJOR.MINOR.PATCH` first. `model` writes to standard output. The Python command (`python -m wesley_parley_vous python`) reads the model from `--model` or standard input and writes the module to `--out` or standard output. Both treat their input as data: nothing in it is executed. Treat generated code as you would any code you did not write, and review it before you ship it.
