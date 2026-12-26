# syntax=docker/dockerfile:1.7
#
# Hermetic end-to-end check: can Parley-vous generate its schemas and bindings with the pinned
# Wesley and this wesley-parley-vous? Built from a context staged by stage.sh (sources copied
# in, no git remote URL). The dependency-fetch steps below are the only ones that use the
# network. Every build and test step runs with --network=none. The setup steps (the npm, npx and
# bunx links, the e2e user, the clone of Parley-vous from the staged bundle, and the final chown)
# run without --network=none but use no network. Base images are pinned by digest; Cargo and
# Bun resolve from lockfiles; the Python patch release and every package in the Python 3.9 tool
# environment are exact versions, and so is TypeScript (5.9.3, the version wesley-parley-vous's
# tests name). One fetch floats: jq (apt) resolves to whatever is current when the image is built. Ajv 8.17.1 and its dependencies, which the bundle's consumer test installs, are exact (its package-lock.json).

FROM ghcr.io/astral-sh/uv@sha256:a3ea1357342c1a4bf9a0c53a3deb1b55379aefa037338d8113d5771efa01774f AS uv
FROM oven/bun@sha256:3aa040e5445efa09d75bb428a64ba50db13e2b3ac9b6b0c7f145615f62b2ee18 AS bun
FROM node@sha256:be979e5523c76fa4d5ca4ebd3099078f220aa47ec39c48ad5b5df9314debd6eb AS node

FROM rust@sha256:75d26c23c24cc6ea1cdabf0714a6bff8fd7bf3248716043fd7ae86dac7f41b94 AS e2e
COPY --from=uv /uv /usr/local/bin/uv
COPY --from=bun /usr/local/bin/bun /usr/local/bin/bun
# Node and npm: Parley-vous's release-gate tests run `npm pack`, TypeScript's launcher needs `node`, and
# wesley-parley-vous's type-check tests run `npx`.
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
 && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx
# The tests run as an ordinary user: several prove a read-only or unwritable location is handled,
# which root, able to write anywhere, would never see.
RUN useradd --create-home --uid 1000 e2e
RUN ln -s /usr/local/bin/bun /usr/local/bin/bunx
ENV UV_PYTHON_INSTALL_DIR=/opt/python CARGO_TERM_COLOR=never CI=1

COPY src/ /src/
COPY MANIFEST.tsv run.sh /e2e/

# Parley-vous, cloned from the bundle with its history; the clone's remote is removed.
RUN commit="$(awk -F'\t' '$1 == "parley-vous" { print $3 }' /e2e/MANIFEST.tsv)" \
 && git clone -q --no-checkout /src/parley-vous.bundle /work/parley-vous \
 && git -C /work/parley-vous checkout -q -B main "$commit" \
 && git -C /work/parley-vous remote remove origin \
 && git -C /work/parley-vous config user.email e2e@localhost && git -C /work/parley-vous config user.name e2e

# --- Dependency fetch: the only steps with network (see the header for what floats) ---
RUN apt-get update && apt-get install -y --no-install-recommends jq && rm -rf /var/lib/apt/lists/*
RUN uv python install 3.9.25
RUN cd /src/wesley && cargo fetch --locked
RUN cd /src/wesley-parley-vous && cargo fetch --locked
# The crate's suite runs clippy (tests/rust_lints.rs) on the toolchain the image pins, offline, so the
# component is installed here, with the network, for that toolchain and no other.
RUN rustup component add clippy
# Parley-vous pins its own Rust toolchain (rust-toolchain.toml) with wasm32 targets to build and
# stage packages/parley-vous/core/parley-vous.wasm; install it and fetch its locked crates here so
# the build and bun test run offline.
RUN cd /work/parley-vous && rustup show active-toolchain && cargo fetch --locked
RUN cd /work/parley-vous && bun install --frozen-lockfile
RUN uv venv -q --python 3.9.25 /venv/py39 \
 && uv pip install -q --python /venv/py39/bin/python \
      "setuptools==82.0.1" "wheel==0.48.0" "mypy==1.19.1" "mypy-extensions==1.1.0" \
      "typing-extensions==4.16.0" "tomli==2.5.0" "pathspec==1.1.1" "packaging==26.3" "librt==0.16.0"
# typescript@5.9.3 for wesley-parley-vous's `npx -p typescript@5.9.3 tsc` tests, cached for the e2e user.
RUN su e2e -c "npx --yes -p typescript@5.9.3 tsc --version"
# Ajv 8.17.1 and its dependencies, exact from the consumer test's lockfile, which the test installs
# with `npm ci`; this fills the cache it installs from once the network is gone.
RUN su e2e -c "mkdir -p /home/e2e/ajv-warm && cp /src/wesley-parley-vous/crates/wesley-parley-vous/tests/ajv/package.json /src/wesley-parley-vous/crates/wesley-parley-vous/tests/ajv/package-lock.json /home/e2e/ajv-warm/ && cd /home/e2e/ajv-warm && npm ci --ignore-scripts --no-audit --no-fund"
# Pre-warm Parley-vous's npm runtime dependencies (ajv, ajv-formats) into /home/e2e/.npm so
# hello-rust.test.ts and hello-typescript.test.ts can install packed tarballs offline.
RUN su e2e -c "mkdir -p /home/e2e/pv-npm-warm && cd /home/e2e/pv-npm-warm && npm init -y >/dev/null && npm install --ignore-scripts --no-audit --no-fund ajv@8.20.0 ajv-formats@3.0.1"

# --- Hermetic from here: no network ---
RUN --network=none cd /src/wesley && cargo build --release --offline --locked -p wesley-cli \
 && install -m 0755 target/release/wesley /usr/local/bin/wesley
RUN --network=none cd /src/wesley-parley-vous && cargo build --release --offline --locked \
 && install -m 0755 target/release/wesley-parley-vous /usr/local/bin/wesley-parley-vous
# Its test binaries too, two links at a time: each links all of swc, and ten at once exceed a
# 4 GB Docker VM (the linker is killed). The run then only executes them.
RUN --network=none cd /src/wesley-parley-vous && cargo test --offline --locked --no-run -j 2
# Build and stage Parley-vous's Wasm core (checked against packages/parley-vous/core/identity.json)
# before its own gate (bun test) runs offline.
RUN --network=none cd /work/parley-vous && CARGO_NET_OFFLINE=true bun scripts/pack-core.ts --npm
RUN --network=none uv pip install -q --offline --no-deps --no-build-isolation \
      --python /venv/py39/bin/python /src/wesley-python /src/wesley-parley-vous/python

# Hand the build products to the test user; npm may only use its cache from here on.
RUN chown -R e2e:e2e /work /src /venv /usr/local/cargo /e2e
ENV PATH="/venv/py39/bin:${PATH}" npm_config_offline=true
USER e2e
WORKDIR /work/parley-vous
ENTRYPOINT ["/e2e/run.sh"]
