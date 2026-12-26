#!/usr/bin/env bash
# Each check is a function passed to `step` by name, which shellcheck cannot see.
# shellcheck disable=SC2329
# The end-to-end check, run inside the hermetic image with --network none, in a clone of
# Parley-vous.
# Each step reports PASS or FAIL; the run continues so one pass shows every result, and exits 1 if
# any step failed. Generated files go under /out (mount it to keep them).
set -uo pipefail

# Each run writes to its own new directory under the mount; nothing is ever deleted.
# mktemp -d creates the directory atomically, so two runs started in the same second never share it.
out="$(mktemp -d "/out/run-$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")" || exit 1
# mktemp makes it 0700, owned by the container's user (e2e, uid 1000), so a host user with another
# uid (the CI runner, or anyone on Linux) could not read the results; they are logs and generated
# files, not secrets.
chmod 0755 "$out" || exit 1
echo "output: $out"
results=()
failed=0

step() {
  local name="$1"
  shift
  echo
  echo "=== $name"
  "$@"
  case $? in
    0) results+=("PASS      $name") ;;
    *) results+=("FAIL      $name"); failed=$((failed + 1)) ;;
  esac
}

count_files() { find "$1" -maxdepth 1 -type f | wc -l | tr -d ' '; }
count_schemas() { find "$1" -maxdepth 1 -type f -name '*.schema.json' | wc -l | tr -d ' '; }

sdl=spec/parley-vous.graphql
pin="$(jq -r .config.wesley package.json)"

# The check is hermetic only without a network: any interface besides loopback, or a name that
# resolves, fails this step (run it with `docker run --network none`).
versions() {
  local network=none iface
  for iface in /sys/class/net/*; do
    [ "${iface##*/}" = lo ] || network=AVAILABLE
  done
  getent hosts example.com >/dev/null 2>&1 && network=AVAILABLE
  echo "network: $network ($(cd /sys/class/net && echo *))"
  if [ "$network" != none ]; then
    echo "the network is available; run the check with docker run --network none"
    return 1
  fi
  echo "wesley $(wesley --version) (Parley-vous pins $pin)"
  echo "wesley-parley-vous at $(command -v wesley-parley-vous)"
  python3 --version
  echo "bun $(bun --version)"
  # The image has no column(1); align the manifest with awk.
  awk -F'\t' '{ printf "%-26s %-16s %-42s %s\n", $1, $2, $3, $4 }' /e2e/MANIFEST.tsv || return 1
  [ "$(wesley --version)" = "$pin" ]
}

# 1. Parley-vous's own gate, unchanged, with the pinned Wesley on PATH (CI=1: the SDL test may not skip).
# hello-rust.test.ts and hello-typescript.test.ts set npm_config_cache to an empty scratch dir, so
# prepend a shim that directs `npm install` to the image's pre-warmed offline cache.
parley_gate() {
  local shim_dir
  shim_dir="$(mktemp -d "$out/npm-shim-XXXXXX")" || return 1
  cat > "$shim_dir/npm" <<'EOF'
#!/usr/bin/env bash
if [ "${1:-}" = install ] && [ -d /home/e2e/.npm ]; then
  exec env npm_config_cache=/home/e2e/.npm /usr/local/bin/npm "$@"
fi
exec /usr/local/bin/npm "$@"
EOF
  chmod +x "$shim_dir/npm" || return 1
  PATH="$shim_dir:$PATH" bun test && bun run check && bun run typecheck
}

lower() { wesley schema lower --schema "$sdl" --json > "$out/ir.json"; }

# 2. The generated schemas equal the hand-written ones as JSON values (rule (A)).
schemas_equal() {
  wesley-parley-vous json-schema --ir "$out/ir.json" --out "$out/schemas" || return 1
  local n=0 bad=0 f id
  for f in schemas/*.schema.json; do
    id="$(basename "$f")"
    n=$((n + 1))
    if ! cmp -s <(jq -S . "$f") <(jq -S . "$out/schemas/$id"); then
      echo "differs: $id"
      bad=$((bad + 1))
    fi
  done
  echo "$((n - bad)) of $n schemas equal as JSON values; $(count_schemas "$out/schemas") generated"
  [ "$bad" -eq 0 ] && [ "$n" -gt 0 ] && [ "$(count_schemas "$out/schemas")" -eq "$n" ]
}

# 2b. wesley-parley-vous's fixtures and goldens are current: Parley-vous's SDL renders to the staged
#     fixture schemas (as JSON values) and to the staged model, TypeScript and Python goldens (byte
#     for byte). Step 2 compares with Parley-vous's own schemas, so a change Parley-vous makes to
#     both its SDL and its schemas (a constraint or a description) passes there and fails here.
fixtures_current() {
  local wp=/src/wesley-parley-vous dir="$out/fixtures-current" bad=0 n=0 f id
  local fixtures="$wp/crates/wesley-parley-vous/tests/fixtures/parley-vous/schemas"
  local golden="$wp/crates/wesley-parley-vous/tests/golden"
  mkdir -p "$dir" || return 1
  wesley-parley-vous json-schema --ir "$out/ir.json" --out "$dir/schemas" || return 1
  for f in "$fixtures"/*.schema.json; do
    id="$(basename "$f")"
    n=$((n + 1))
    if ! cmp -s <(jq -S . "$f") <(jq -S . "$dir/schemas/$id"); then
      echo "differs from wesley-parley-vous's fixture: $id"
      diff -u <(jq -S . "$f") <(jq -S . "$dir/schemas/$id") | head -20
      bad=$((bad + 1))
    fi
  done
  local expected
  expected="$(count_schemas "$fixtures")"
  if [ "$expected" -eq 0 ] || [ "$n" -ne "$expected" ] || [ "$(count_schemas "$dir/schemas")" -ne "$n" ]; then
    echo "$(count_schemas "$dir/schemas") schemas generated; the fixtures hold $expected"
    bad=$((bad + 1))
  fi
  wesley-parley-vous model --ir "$out/ir.json" > "$dir/model.json" || return 1
  wesley-parley-vous typescript --ir "$out/ir.json" --out "$dir/messages.generated.ts" || return 1
  python3 -m wesley_parley_vous python --model "$dir/model.json" --out "$dir/messages.py" || return 1
  for f in "$golden/model.json" "$golden/messages.generated.ts" "$wp/python/tests/golden/messages.py"; do
    if ! cmp -s "$f" "$dir/$(basename "$f")"; then
      echo "differs from wesley-parley-vous's golden: ${f#"$wp"/}"
      diff -u "$f" "$dir/$(basename "$f")" | head -20
      bad=$((bad + 1))
    fi
  done
  if [ "$bad" -ne 0 ]; then
    echo "Parley-vous's SDL has moved past wesley-parley-vous's fixtures at the PROVENANCE commit; refresh the fixtures and goldens"
    return 1
  fi
  echo "$n of $n schemas equal wesley-parley-vous's fixtures as JSON values; the model, TypeScript and Python goldens are byte-identical"
}

# 3. Every message version checks against the released snapshots (spec §4.5). Parley-vous has
#    released nothing (it has no schemas/released/), so the check runs against an empty history and
#    every one of the 17 messages must be New. A released snapshot appearing fails this step, so
#    that it is changed deliberately to check against it.
versions_check() {
  if [ -e schemas/released ]; then
    echo "schemas/released exists: Parley-vous has released a schema; check against it instead"
    return 1
  fi
  mkdir -p "$out/released-none" || return 1
  wesley-parley-vous versions --ir "$out/ir.json" --released "$out/released-none" > "$out/versions.txt" || { cat "$out/versions.txt"; return 1; }
  cat "$out/versions.txt"
  local new total expected
  new="$(grep -c ': New$' "$out/versions.txt")"
  total="$(wc -l < "$out/versions.txt" | tr -d ' ')"
  expected="$(count_schemas schemas)"
  echo "$new of $total message versions are New"
  [ "$total" -gt 0 ] && [ "$new" -eq "$total" ] && [ "$total" -eq "$expected" ]
}

# 4. The generated schemas become the source. Validation cannot differ (step 2 proves every schema
#    equal as a JSON value, and validation reads only the value), so this step finds whatever else
#    in Parley-vous observes bytes. Under Parley the only refusal was the rule that a top-level
#    schema is byte-identical to its released snapshot; Parley-vous has released nothing, so its
#    check must accept the swap outright, and any refusal fails the step.
schemas_as_source() {
  cp "$out/schemas/"*.schema.json schemas/ || return 1
  bun run check > "$out/check.jsonl" 2>&1 && { echo "Parley-vous's check accepts the generated schemas"; return 0; }
  grep '"event":"error"' "$out/check.jsonl" || tail -20 "$out/check.jsonl"
  return 1
}

# 5. TypeScript: the generated module type-checks in the parley-vous package (writer and reader in
#    one) under Parley-vous's own compiler and settings, and a valid use passes while invalid uses
#    fail.
typescript() {
  wesley-parley-vous typescript --ir "$out/ir.json" --out "$out/messages.generated.ts" || return 1
  cp "$out/messages.generated.ts" packages/parley-vous/src/messages.generated.ts || return 1
  bun run typecheck || return 1
  # The fixtures import "../../golden/messages.generated", so mirror wesley-parley-vous's tests/
  # layout, and run Parley-vous's compiler from there: with no tsconfig.json in the directory, files
  # on the command line are what it checks.
  local tsc="$PWD/node_modules/.bin/tsc" dir="$out/ts-uses" fixtures=/src/wesley-parley-vous/crates/wesley-parley-vous/tests/typescript
  mkdir -p "$dir/golden" "$dir/typescript/pass" "$dir/typescript/fail"
  cp "$out/messages.generated.ts" "$dir/golden/"
  cp "$fixtures/pass/"*.ts "$dir/typescript/pass/"
  cp "$fixtures/fail/"*.ts "$dir/typescript/fail/"
  local flags=(--noEmit --strict --target es2022 --module es2022 --moduleResolution bundler)
  (cd "$dir" && "$tsc" "${flags[@]}" golden/messages.generated.ts typescript/pass/*.ts) || return 1
  echo "a valid use type-checks under Parley-vous's TypeScript ($("$tsc" --version))"
  local f ok=0
  for f in "$dir/typescript/fail/"*.ts; do
    if (cd "$dir" && "$tsc" "${flags[@]}" golden/messages.generated.ts "typescript/fail/$(basename "$f")") >/dev/null 2>&1; then
      echo "expected a type error: $(basename "$f")"
      ok=1
    fi
  done
  [ "$ok" -eq 0 ] && echo "every invalid use is a type error ($(count_files "$dir/typescript/fail"))"
  return "$ok"
}

# 6. Python: the generated module is stdlib-only, imports on 3.9 and passes mypy --strict; spliced
#    into the vendorable writer, the writer's own suite still passes.
python_bindings() {
  wesley-parley-vous model --ir "$out/ir.json" | python3 -m wesley_parley_vous python --out "$out/messages.py" || return 1
  python3 -I -c "import ast, sys; tree = ast.parse(open('$out/messages.py').read()); mods = {n.module for n in ast.walk(tree) if isinstance(n, ast.ImportFrom)} | {a.name for n in ast.walk(tree) if isinstance(n, ast.Import) for a in n.names}; bad = mods - set(sys.stdlib_module_names if hasattr(sys, 'stdlib_module_names') else {'typing'}); print('imports:', sorted(mods)); sys.exit(1 if bad - {'typing'} else 0)" \
    && python3 -c "import importlib.util as u; s = u.spec_from_file_location('m', '$out/messages.py'); m = u.module_from_spec(s); s.loader.exec_module(m); print('imported', len([k for k in dir(m) if not k.startswith('_')]), 'names')" \
    && python3 -m mypy --strict --python-version 3.9 "$out/messages.py" || return 1
  local writer=packages/parley-emit-py/parley_emit.py
  python3 - "$writer" "$out/messages.py" <<'PY' || return 1
import sys
writer, generated = sys.argv[1], sys.argv[2]
text = open(writer).read()
block = "# BEGIN WESLEY\n" + open(generated).read() + "# END WESLEY\n"
marker = "# END SCHEMAS\n"
assert marker in text, "no END SCHEMAS marker"
open(writer, "w").write(text.replace(marker, marker + "\n" + block, 1))
PY
  (cd packages/parley-emit-py && python3 -m unittest discover -s tests >/dev/null 2>"$out/py-tests.log"; rc=$?; tail -3 "$out/py-tests.log"; exit "$rc") \
    && python3 -I "$writer" --vendor-info >/dev/null
}

# 0. The generator's format names equal the names in Parley-vous's conformance file, for the commit
#    built here. This runs before any generation, so a format that Parley-vous adds and uses in its
#    SDL is reported as a name only Parley-vous has, not as a generation failure first. The REQUIRE
#    variable makes a missing checkout a failure, not a skip.
format_names_agree() {
  local rc=0
  (cd /src/wesley-parley-vous && PARLEY_VOUS_DIR=/work/parley-vous PARLEY_VOUS_REQUIRE_CHECKOUT=1 cargo test --offline --locked -j 2 --test format_names) > "$out/format-names.log" 2>&1 || rc=$?
  grep -E "^test |^test result|panicked|differ|Only in|^error" "$out/format-names.log"
  return "$rc"
}

# 7. Rust: the generated module for Parley-vous's SDL is the one wesley-parley-vous compiles and
#    round-trips in its own suite, which runs here offline. A generated module that differs from
#    the golden fails the step: the suite compiles only the golden, so it would prove nothing.
rust_bindings() {
  local golden=/src/wesley-parley-vous/crates/wesley-parley-vous/tests/golden/messages.rs
  wesley-parley-vous rust --ir "$out/ir.json" --out "$out/messages.rs" || return 1
  if cmp -s "$out/messages.rs" "$golden"; then
    echo "messages.rs equals wesley-parley-vous's compiled, round-tripped golden"
  else
    echo "messages.rs differs from wesley-parley-vous's golden: Parley-vous's SDL has moved past the fixture at the PROVENANCE commit; refresh the fixtures and goldens"
    diff -u "$golden" "$out/messages.rs" | head -40
    return 1
  fi
  local rc=0
  # The format names are compared in their own step, earlier (format_names_agree); the same variables
  # here keep the whole suite from skipping that comparison.
  (cd /src/wesley-parley-vous && PARLEY_VOUS_DIR=/work/parley-vous PARLEY_VOUS_REQUIRE_CHECKOUT=1 cargo test --offline --locked -j 2) > "$out/cargo-test.log" 2>&1 || rc=$?
  grep -E "^test result|FAILED|panicked|^error" "$out/cargo-test.log"
  return "$rc"
}

step "toolchain and pins" versions
step "Parley-vous's own gate (bun test, check, typecheck)" parley_gate
step "format names: the generator's equal Parley-vous's conformance file" format_names_agree
step "lower Parley-vous's SDL with the pinned Wesley" lower
step "generated schemas equal the hand-written ones as JSON values" schemas_equal
step "wesley-parley-vous's fixtures and goldens are current with Parley-vous's SDL" fixtures_current
step "every message version is New: Parley-vous has released no schema" versions_check
step "TypeScript types type-check in the parley-vous package; invalid uses fail" typescript
step "Python TypedDicts: stdlib-only, mypy --strict on 3.9, spliced writer's suite passes" python_bindings
step "Rust types: wesley-parley-vous's suite offline" rust_bindings
step "generated schemas as the source: Parley-vous's check accepts them" schemas_as_source

echo
echo "=== Summary"
printf '%s\n' "${results[@]}"
[ "$failed" -eq 0 ] && echo "ALL PASSED" || echo "$failed step(s) failed"
exit $(( failed > 0 ))
