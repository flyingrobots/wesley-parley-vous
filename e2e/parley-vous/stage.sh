#!/usr/bin/env bash
# Stages a hermetic Docker build context for the Parley-vous end-to-end check.
#
# Every source goes in by copy, from committed git objects in local checkouts: no working tree is
# read, no network is used, and no git remote URL enters the context outside npm's repository
# metadata. Parley-vous goes in as a git bundle (its tests read its history); every other
# repository as a plain tree. The harness (the
# Dockerfile and run.sh) is copied from the staged generator tree, so it is the GENERATOR_REF
# commit's own, whatever this script's working tree holds.
#
#   e2e/parley-vous/stage.sh <context-dir>
#
# Environment overrides (defaults in brackets):
#   GIT_ROOT        directory holding the checkouts [~/git]
#   PARLEY_DIR      the Parley-vous checkout [$GIT_ROOT/parley-vous, else $GIT_ROOT/parley]
#   PARLEY_REF      [origin/main]   WESLEY_REF     [v0.3.0-alpha.4]
#   GENERATOR_REF   commit of wesley-parley-vous, read from the repository holding this script [HEAD]
#   TARGETS_REF     ref used for every generic wesley-* target repository: their first releases,
#                   wesley-json-schema, wesley-typescript-syntax and wesley-rust-syntax
#                   0.1.0-alpha.1 and wesley-python 0.1.0a1 [v0.1.0-alpha.1]
set -euo pipefail

ctx="${1:?usage: stage.sh <context-dir>}"
git_root="${GIT_ROOT:-$HOME/git}"
parley_ref="${PARLEY_REF:-origin/main}"
wesley_ref="${WESLEY_REF:-v0.3.0-alpha.4}"
generator_ref="${GENERATOR_REF:-HEAD}"
targets_ref="${TARGETS_REF:-v0.1.0-alpha.1}"
here="$(cd "$(dirname "$0")" && pwd)"
if [ -n "${PARLEY_DIR:-}" ]; then
  parley="$PARLEY_DIR"
elif [ -d "$git_root/parley-vous" ]; then
  parley="$git_root/parley-vous"
else
  parley="$git_root/parley"
fi

if [ -e "$ctx" ] && [ -n "$(command ls -A "$ctx" 2>/dev/null)" ]; then
  echo "error: $ctx exists and is not empty; give a new directory" >&2
  exit 2
fi
mkdir -p "$ctx/src"
# Absolute from here on: some git commands below run with -C, which would read a relative path
# against another directory.
ctx="$(CDPATH='' cd -- "$ctx" && pwd)"

manifest="$ctx/MANIFEST.tsv"
printf 'repository\tref\tcommit\tform\n' > "$manifest"

commit_of() { git -C "$1" rev-parse --verify --quiet "$2^{commit}"; }

# Parley-vous: a bundle of main's full history, so its release-eligibility tests can read it.
parley_commit="$(commit_of "$parley" "$parley_ref")" || { echo "error: $parley_ref not found in $parley" >&2; exit 1; }
# A bundle holds only named refs, and PARLEY_REF may be a raw commit id. So the commit is named
# refs/heads/main, with every tag beside it, in a scratch repository under the context that borrows
# the checkout's objects (git alternates); the checkout's own refs are never changed. .dockerignore
# keeps the scratch repository out of the build.
scratch_git="$ctx/stage-work/parley-vous.git"
git init -q --bare "$scratch_git"
parley_objects="$(cd "$parley" && cd "$(git rev-parse --git-common-dir)/objects" && pwd)"
printf '%s\n' "$parley_objects" > "$scratch_git/objects/info/alternates"
git -C "$parley" for-each-ref --format='create %(refname) %(objectname)' refs/tags | git -C "$scratch_git" update-ref --stdin
git -C "$scratch_git" update-ref refs/heads/main "$parley_commit"
printf 'stage-work\n' > "$ctx/.dockerignore"
git -C "$scratch_git" bundle create -q "$ctx/src/parley-vous.bundle" refs/heads/main --tags
git -C "$scratch_git" bundle list-heads "$ctx/src/parley-vous.bundle" | grep -q "^$parley_commit refs/heads/main$" || { echo "error: the bundle does not hold $parley_commit as refs/heads/main" >&2; exit 1; }
printf 'parley-vous\t%s\t%s\tbundle\n' "$parley_ref" "$parley_commit" >> "$manifest"

# Every other repository: the committed tree only, staged as src/<name>.
stage_tree() {
  local name="$1" dir="$2" ref="$3" commit
  commit="$(commit_of "$dir" "$ref")" || { echo "error: $ref not found in $dir" >&2; exit 1; }
  mkdir -p "$ctx/src/$name"
  git -C "$dir" archive --format=tar "$commit" | tar -x -C "$ctx/src/$name"
  printf '%s\t%s\t%s\ttree\n' "$name" "$ref" "$commit" >> "$manifest"
}
stage_tree wesley "$git_root/wesley" "$wesley_ref"
# The generator under test is the commit this script belongs to, not another checkout's.
stage_tree wesley-parley-vous "$(git -C "$here" rev-parse --show-toplevel)" "$generator_ref"
for repo in wesley-json-schema wesley-typescript wesley-rust wesley-python; do
  stage_tree "$repo" "$git_root/$repo" "$targets_ref"
done

# wesley-parley-vous pins the generic targets by git URL. In the staged copy each becomes a path
# dependency on the staged tree, its lockfile git source is dropped (a package without a source is
# a path package), and its locked version becomes the staged crate's own, so `--locked` still
# holds and no URL is ever resolved or fetched.
wp="$ctx/src/wesley-parley-vous"

# The repository pins the generic targets at git revisions, but the image builds their release
# tags. Each pin is recorded next to its tag, and staging stops unless the library source is the
# same at both. The one difference allowed is a line setting the package's __version__, which a
# release changes by design.
check_pin() {
  local repo="$1" src="$2" pin="$3" pin_commit tag_commit diff changed note
  [ -n "$pin" ] || { echo "error: no pinned revision found for $repo" >&2; exit 1; }
  pin_commit="$(commit_of "$git_root/$repo" "$pin")" || { echo "error: pinned revision $pin not found in $git_root/$repo" >&2; exit 1; }
  tag_commit="$(commit_of "$git_root/$repo" "$targets_ref")" || { echo "error: $targets_ref not found in $git_root/$repo" >&2; exit 1; }
  diff="$(git -C "$git_root/$repo" diff -U0 "$pin_commit" "$tag_commit" -- "$src")" || { echo "error: cannot diff $repo" >&2; exit 1; }
  # grep exits 1 when nothing is left, which means no difference beyond __version__.
  changed="$(printf '%s\n' "$diff" | grep -E '^[-+]' | grep -vE '^(\+\+\+|---) (a/|b/|/dev/null)' | grep -vE '^[-+]__version__ = "[^"]*"$')" || changed=""
  if [ -n "$changed" ]; then
    printf '%s\n' "$changed" >&2
    echo "error: $repo's library source ($src) differs between the pinned $pin and $targets_ref" >&2
    exit 1
  fi
  note="src equals $targets_ref"
  [ -z "$diff" ] || note="src equals $targets_ref except __version__"
  printf 'pin:%s\t%s\t%s\t%s\n' "$repo" "$pin" "$pin_commit" "$note" >> "$manifest"
}
pin_of_crate() {
  CRATE="$1" perl -ne 'print "$1\n" if /^\Q$ENV{CRATE}\E = \{\s*git\s*=\s*"[^"]*",\s*rev\s*=\s*"([0-9a-f]+)"\s*\}/' "$wp/crates/wesley-parley-vous/Cargo.toml"
}
check_pin wesley-json-schema crates/wesley-json-schema/src "$(pin_of_crate wesley-json-schema)"
check_pin wesley-typescript crates/wesley-typescript-syntax/src "$(pin_of_crate wesley-typescript-syntax)"
check_pin wesley-rust crates/wesley-rust-syntax/src "$(pin_of_crate wesley-rust-syntax)"
# wesley-python is required as one published release (flyingrobots/wesley-parley-vous#11), not a git
# revision; the image installs the release's source from its tag, so the two must name one version.
check_release() {
  local repo=wesley-python pin tag_commit tag_version
  pin="$(perl -ne 'print "$1\n" if /^dependencies = \["wesley-python==([^"]+)"\]$/' "$wp/python/pyproject.toml")"
  [ -n "$pin" ] || { echo "error: python/pyproject.toml requires no single exact wesley-python release" >&2; exit 1; }
  tag_commit="$(commit_of "$git_root/$repo" "$targets_ref")" || { echo "error: $targets_ref not found in $git_root/$repo" >&2; exit 1; }
  tag_version="$(git -C "$git_root/$repo" show "$tag_commit:src/wesley_python/__init__.py" | perl -ne 'print "$1\n" if /^__version__ = "([^"]+)"$/')"
  if [ "$pin" != "$tag_version" ]; then
    echo "error: wesley-parley-vous requires wesley-python==$pin but $targets_ref is version ${tag_version:-unknown}" >&2
    exit 1
  fi
  printf 'pin:%s\t==%s\t%s\trelease equals %s\n' "$repo" "$pin" "$tag_commit" "$targets_ref" >> "$manifest"
}
check_release

manifest_of() { echo "$ctx/src/$1/crates/$2/Cargo.toml"; }
for pair in wesley-json-schema:wesley-json-schema wesley-typescript:wesley-typescript-syntax wesley-rust:wesley-rust-syntax; do
  repo="${pair%%:*}" crate="${pair#*:}"
  version="$(perl -ne 'if (/^version = "([^"]+)"/) { print $1; exit }' "$(manifest_of "$repo" "$crate")")"
  [ -n "$version" ] || { echo "error: no version in $(manifest_of "$repo" "$crate")" >&2; exit 1; }
  # perl -i edits in place and leaves no backup file behind (scratch files are never deleted by
  # this script).
  CRATE="$crate" REPO="$repo" perl -pi -e 's#^\Q$ENV{CRATE}\E = \{ git = [^}]*\}#$ENV{CRATE} = { path = "../../../$ENV{REPO}/crates/$ENV{CRATE}" }#' "$wp/crates/wesley-parley-vous/Cargo.toml"
  CRATE="$crate" VERSION="$version" perl -0pi -e 's#(name = "\Q$ENV{CRATE}\E"\n)version = "[^"]*"\n#${1}version = "$ENV{VERSION}"\n#' "$wp/Cargo.lock"
  printf '%s\t%s\t-\tpath\n' "$crate" "$version" >> "$manifest"
done
perl -ni -e 'print unless /^source = "git\+https:\/\/github\.com\/flyingrobots\/wesley-/' "$wp/Cargo.lock"

# The harness comes from the generator commit's tree, not from this working tree, and is recorded.
generator_commit="$(awk -F'\t' '$1 == "wesley-parley-vous" { print $3 }' "$manifest")"
for f in Dockerfile run.sh; do
  [ -f "$wp/e2e/parley-vous/$f" ] || { echo "error: $generator_ref has no e2e/parley-vous/$f" >&2; exit 1; }
done
cp "$wp/e2e/parley-vous/Dockerfile" "$wp/e2e/parley-vous/run.sh" "$ctx/"
printf 'harness\t%s\t%s\tgenerator tree: e2e/parley-vous/{Dockerfile,run.sh}\n' "$generator_ref" "$generator_commit" >> "$manifest"
# The URL guard scans the staged trees and Parley-vous's tree at the staged commit (the bundle is
# binary, so grep cannot read it; its tree is extracted under stage-work/ instead). The one URL
# allowed is npm's `repository` field in a package.json: metadata that no step resolves.
url_patterns=(-e 'git\+(https|ssh)://' -e '\{ *git *= *"' -e 'url = (https|git@)')
url_regex='git\+(https|ssh)://|\{ *git *= *"|url = (https|git@)'
# Exit 0 when the package.json at $1 holds no URL once its repository field is removed; 1 when it
# does; perl dies (nonzero) when it is not valid JSON.
only_repository_url() {
  URL_REGEX="$url_regex" perl -MJSON::PP -0777 -e '
    local $/; open(my $fh, "<", $ARGV[0]) or die "$ARGV[0]: $!\n"; my $j = JSON::PP->new->decode(<$fh>);
    delete $j->{repository} if ref $j eq "HASH";
    exit(JSON::PP->new->canonical->encode($j) =~ /$ENV{URL_REGEX}/ ? 1 : 0);' "$1"
}
# Prints each file under $1 that holds a git remote URL outside npm repository metadata.
urls_outside_metadata() {
  local files f status=0
  files="$(grep -rIlE --exclude=MANIFEST.tsv "${url_patterns[@]}" "$1")" || status=$?
  if [ "$status" -gt 1 ]; then
    echo "error: the URL guard cannot scan $1" >&2
    return 2
  fi
  [ -n "$files" ] || return 0
  while IFS= read -r f; do
    if [ "${f##*/}" = package.json ] && only_repository_url "$f"; then continue; fi
    printf '%s\n' "$f"
  done <<< "$files"
}
parley_tree="$ctx/stage-work/parley-vous-tree"
mkdir -p "$parley_tree"
git -C "$scratch_git" archive --format=tar "$parley_commit" | tar -x -C "$parley_tree"
found_staged="$(urls_outside_metadata "$ctx/src")"
found_parley="$(urls_outside_metadata "$parley_tree")"
if [ -n "$found_staged$found_parley" ]; then
  [ -z "$found_staged" ] || printf '%s\n' "$found_staged" >&2
  [ -z "$found_parley" ] || printf '%s\n' "$found_parley" >&2
  echo "error: a git remote URL reached the build context" >&2
  exit 1
fi
echo "staged $(($(grep -cE '(tree|bundle)$' "$manifest"))) repositories into $ctx"
column -t -s $'\t' "$manifest"
