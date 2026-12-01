# wesley-parley-vous (Python)

Parley-vous's message types as standard-library Python `TypedDict` classes, for Python 3.9 or later.

The Rust crate [`wesley-parley-vous`](https://github.com/flyingrobots/wesley-parley-vous) interprets Parley-vous's GraphQL vocabulary once into a model and prints it with `wesley-parley-vous model`. This package reads that model and renders the Python module, through [wesley-python](https://pypi.org/project/wesley-python/)'s syntax API.

```sh
pip install wesley-parley-vous==0.1.0a1
wesley-parley-vous model --ir parley-vous.ir.json > model.json
python -m wesley_parley_vous python --model model.json --out messages.py
```

`python -m wesley_parley_vous python` reads the model from `--model` or standard input and writes the module to `--out` or standard output. The same command is installed as `wesley-parley-vous-python python`.

This is a pre-release (`0.1.0a1`); pip installs it when it is named exactly. See the [repository](https://github.com/flyingrobots/wesley-parley-vous) for the rules the generator follows and the [changelog](https://github.com/flyingrobots/wesley-parley-vous/blob/main/CHANGELOG.md).

Licensed under the Apache License 2.0; `LICENSE` and `NOTICE` ship with the package.
