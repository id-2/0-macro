#!/usr/bin/env bash
# Exercise the real planner, Git transport, and replay against disposable repositories.
set -euo pipefail

here=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/rox-intake-test.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
host="$work/fixture.git"
git init -q --bare --template= "$host"
git --git-dir="$host" config uploadpack.allowFilter true
git --git-dir="$host" config uploadpack.allowAnySHA1InWant true
export GIT_AUTHOR_NAME='ROX fixture' GIT_AUTHOR_EMAIL='fixture@example.invalid'
export GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME" GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"
export GIT_AUTHOR_DATE='2026-01-01T00:00:00Z'
export GIT_COMMITTER_DATE="$GIT_AUTHOR_DATE"
g() { git --git-dir="$host" "$@"; }
blob() { printf '%s\n' "$1" | g hash-object -w --stdin; }
tree() { printf '100644 blob %s\tbrand.txt\n100644 blob %s\tserver.txt\n' "$1" "$2" | g mktree; }

old_brand=$(blob Macro)
rox_brand=$(blob Rox)
incompatible_brand=$(blob Other)
old_server=$(blob server-v1)
new_server=$(blob server-v2)
base=$(printf 'base\n' | g commit-tree "$(tree "$old_brand" "$old_server")")
rox=$(printf 'rox\n' | g commit-tree "$(tree "$rox_brand" "$old_server")" -p "$base")
upstream=$(printf 'upstream\n' | g commit-tree "$(tree "$old_brand" "$new_server")" -p "$base")
conflict=$(printf 'conflicting upstream\n' | g commit-tree "$(tree "$incompatible_brand" "$old_server")" -p "$base")
expected=$(tree "$rox_brand" "$new_server")
for ref in base rox upstream conflict; do
  g update-ref "refs/heads/$ref" "${!ref}"
done
pinned_upstream=$upstream

source "$here/intake.sh"
# Permit local Git transport only for the fixture; it never calls a provider.
git_clean() {
  env -i PATH="$PATH" HOME="$scratch" GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
    GIT_NO_LAZY_FETCH=1 git -c protocol.file.allow=always "$@"
}
rox_remote="file://$host"
upstream_remote=$rox_remote
start_case() {
  scratch="$work/$1"
  mkdir "$scratch"
  repo="$scratch/objects.git"
  git_clean init -q --bare --template= "$repo"
  git_clean -C "$repo" fetch -q --filter=blob:none "$rox_remote" \
    refs/heads/base:refs/test/base refs/heads/rox:refs/test/rox \
    refs/heads/upstream:refs/test/upstream refs/heads/conflict:refs/test/conflict
  output="$scratch/report.json"
  replay_output="$scratch/result.json"
  skip_no_upstream=false
}

start_case clean
[[ -n $(missing_objects "$rox^{tree}" "$upstream^{tree}") ]]
plan_and_replay
python3 -B - "$output" "$replay_output" "$expected" <<'PY'
import hashlib
import json
import sys
from pathlib import Path

plan, receipt = (Path(path).read_bytes() for path in sys.argv[1:3])
result = json.loads(receipt)
assert result["tree"] == sys.argv[3]
assert result["plan_sha256"] == hashlib.sha256(plan).hexdigest()
assert result["pins"] == json.loads(plan)["pins"]
PY

start_case blocked
upstream=$conflict
status=0
plan_and_replay || status=$?
[[ $status == 2 && -f $output && ! -e $replay_output ]]

start_case unchanged
upstream=$base
skip_no_upstream=true
plan_and_replay
[[ ! -e $output && ! -e $replay_output ]]

start_case missing
upstream=$pinned_upstream
rox_remote="file://$work/not-a-repository"
status=0
plan_and_replay || status=$?
[[ $status == 1 && -f $output && ! -e $replay_output ]]
printf 'ROX intake fixtures passed.\n'
