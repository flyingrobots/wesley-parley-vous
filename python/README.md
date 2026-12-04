# wesley-parley-vous (Python)

Parley-vous's message and payload types as standard-library Python `TypedDict` classes, for Python 3.9 or later. A payload (an object type marked `@parley_vous_payload`) has no `_schema` and is in no `Line`; a model of payloads alone has no `Line`.

The Rust crate [`wesley-parley-vous`](https://github.com/flyingrobots/wesley-parley-vous) interprets Parley-vous's GraphQL vocabulary once into a model and prints it with `wesley-parley-vous model`. This package reads that model and renders the Python module, through [wesley-python](https://pypi.org/project/wesley-python/)'s syntax API.

This package renders; it does not read GraphQL. The model it reads comes from the Rust binary `wesley-parley-vous`, which `pip` does not install, and the binary reads the IR that Wesley's `wesley schema lower --json` writes. So the whole path needs three tools:

```sh
pip install wesley-parley-vous==0.1.0a3
cargo install wesley-parley-vous --version =0.1.0-alpha.3 --locked
cargo install wesley-cli --version =0.3.0-alpha.4 --locked   # provides `wesley`

wesley schema lower --schema parley-vous.graphql --json > parley-vous.ir.json
wesley-parley-vous model --ir parley-vous.ir.json > model.json
python -m wesley_parley_vous python --model model.json --out messages.py
```

`python -m wesley_parley_vous python` reads the model from `--model` or standard input and writes the module to `--out` or standard output. The same command is installed as `wesley-parley-vous-python python`.

This is a pre-release (`0.1.0a3`); pip installs it when it is named exactly. See the [repository](https://github.com/flyingrobots/wesley-parley-vous) for the rules the generator follows and the [changelog](https://github.com/flyingrobots/wesley-parley-vous/blob/main/CHANGELOG.md).

Licensed under the Apache License 2.0; `LICENSE` and `NOTICE` ship with the package.
