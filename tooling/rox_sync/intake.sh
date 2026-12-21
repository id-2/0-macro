#!/usr/bin/env bash
set -euo pipefail

usage() {
  echo 'Usage: bash intake.sh --output NEW.json [--replay-output NEW.json] [--skip-no-upstream]' >&2
  exit 1
}

# Use only anonymous HTTPS and keep both inputs as Git data, never checked-out code.
git_clean() {
  env -i PATH="$PATH" HOME="$scratch" XDG_CONFIG_HOME="$scratch" \
    GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_NO_REPLACE_OBJECTS=1 GIT_NO_LAZY_FETCH=1 \
    GIT_ASKPASS=/bin/false GIT_TERMINAL_PROMPT=0 git \
    -c credential.helper= -c http.extraHeader= -c http.followRedirects=false \
    -c protocol.allow=never -c protocol.https.allow=always "$@"
}

missing_objects() {
  # Quiet traversal prints only the ?-prefixed missing IDs. The missing mode
  # also prevents Git from implicitly contacting a configured promisor.
  git_clean -C "$repo" rev-list --objects --quiet --missing=print "$@" --
}

hydrate_blobs() {
  local remote="$1" missing
  shift
  # Walk only the pinned trees, and ask upload-pack for each missing object ID,
  # just as Git's promisor fetch does. Do not select a branch or fetch its history.
  missing="$(missing_objects "$@")" || return
  if [[ -n "$missing" ]]; then
    git_clean -C "$repo" -c fetch.negotiationAlgorithm=noop -c fetch.fsckObjects=true \
      fetch --no-tags --no-write-fetch-head --no-recurse-submodules --no-auto-maintenance \
      --filter=blob:none --stdin "$remote" <<< "${missing//\?/}" || return
  fi
}

publish_json() {
  python3 -I -B -c '
import shutil
import sys

with open(sys.argv[1], "rb") as source, open(sys.argv[2], "xb") as output:
    shutil.copyfileobj(source, output)
' "$@"
}

plan_and_replay() {
  if [[ "$skip_no_upstream" == true && "$upstream" == "$base" ]]; then
    echo 'Official upstream is already at the accepted base; no new plan.'
    return 0
  fi

  local status=0 plan="$output" missing
  if [[ -n "$replay_output" ]]; then
    # Keep the planner's exact bytes private so the published plan cannot
    # change the pins or manifest while the blobs are being downloaded.
    plan="$scratch/plan.json"
  fi
  python3 -I -B "$toolbox/sync.py" plan --repo "$repo" \
    --base "$base" --rox "$rox" --upstream "$upstream" --output "$plan" || status=$?
  if (( status == 0 )) && [[ ! -f "$plan" || ( -n "$replay_output" && ! -s "$plan" ) ]]; then
    echo 'The planner returned success without writing the plan.' >&2
    return 1
  fi
  if [[ -z "$replay_output" ]] || (( status != 0 && status != 2 )); then
    return "$status"
  fi
  publish_json "$plan" "$output" || return
  (( status == 0 )) || return "$status"

  hydrate_blobs "$rox_remote" "$rox^{tree}" || return 1
  hydrate_blobs "$upstream_remote" "$base^{tree}" "$upstream^{tree}" || return 1
  missing="$(missing_objects "$base^{tree}" "$rox^{tree}" "$upstream^{tree}")" || return 1
  if [[ -n "$missing" ]]; then
    echo 'The pinned trees still have missing Git objects after hydration.' >&2
    return 1
  fi
  python3 -I -B "$toolbox/sync.py" replay --repo "$repo" \
    --plan "$plan" --output "$scratch/receipt.json" || return
  publish_json "$scratch/receipt.json" "$replay_output"
}

toolbox="$(CDPATH= \cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
# A local fixture can source the functions and supply its own isolated Git
# transport and pins. The executable path below has no transport override.
[[ "${BASH_SOURCE[0]}" == "$0" ]] || return 0

[[ $# -ge 2 && "$1" == --output && -n "$2" ]] || usage
output="$2"
shift 2
skip_no_upstream=false
replay_output=''
while (( $# )); do
  case "$1" in
    --replay-output)
      [[ -z "$replay_output" && $# -ge 2 && -n "$2" ]] || usage
      replay_output="$2"
      shift 2
      ;;
    --skip-no-upstream)
      [[ "$skip_no_upstream" == false ]] || usage
      skip_no_upstream=true
      shift
      ;;
    *) usage ;;
  esac
done
if [[ -e "$output" || -L "$output" ]]; then
  echo 'The output path already exists.' >&2
  exit 1
fi

if [[ -n "$replay_output" && ( "$replay_output" == "$output" || -e "$replay_output" || -L "$replay_output" ) ]]; then
  echo 'The replay output must be a distinct new path.' >&2
  exit 1
fi

rox_remote=https://github.com/id-2/0-macro.git
upstream_remote=https://github.com/macro-inc/macro.git
scratch="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/rox-sync.XXXXXXXX")"
trap 'rm -rf -- "$scratch"' EXIT
repo="$scratch/inputs.git"

git_clean init --quiet --bare --template= "$repo"
git_clean -C "$repo" fetch --filter=blob:none --no-tags --no-recurse-submodules \
  "$rox_remote" \
  refs/heads/rox/work:refs/rox-sync/rox refs/heads/upstream/main:refs/rox-sync/mirror
git_clean -C "$repo" fetch --filter=blob:none --no-tags --no-recurse-submodules \
  "$upstream_remote" refs/heads/main:refs/rox-sync/upstream
rox="$(git_clean -C "$repo" rev-parse --verify 'refs/rox-sync/rox^{commit}')"
mirror="$(git_clean -C "$repo" rev-parse --verify 'refs/rox-sync/mirror^{commit}')"
upstream="$(git_clean -C "$repo" rev-parse --verify 'refs/rox-sync/upstream^{commit}')"

if ! git_clean -C "$repo" merge-base --is-ancestor "$mirror" "$upstream"; then
  echo "Reviewed mirror $mirror is not an ancestor of official Macro main $upstream." >&2
  exit 1
fi
if [[ "$mirror" != "$upstream" ]]; then
  echo 'The mirror is behind; planning with the exact newly fetched official commit.'
fi

original_rox=2a9080e87b1554208d216e50d3bc29c46399dafc
original_upstream=1a64449afee5b55b909bf1468efa8b3e5e5f24ac
# Set only in reviewed control code after adoption of a specific upstream merge.
accepted_upstream=''
base="${accepted_upstream:-$original_upstream}"
if ! git_clean -C "$repo" merge-base --is-ancestor "$original_rox" "$rox"; then
  echo 'rox/work does not descend from the published ROX baseline.' >&2
  exit 1
fi
if [[ ! "$base" =~ ^[0-9a-f]{40}$ ]] ||
   ! git_clean -C "$repo" merge-base --is-ancestor "$original_upstream" "$base"; then
  echo 'The reviewed upstream watermark must be a full SHA descended from the original base.' >&2
  exit 1
fi
if ! merge_base="$(git_clean -C "$repo" merge-base --all "$rox" "$upstream")" || [[ "$merge_base" != "$base" ]]; then
  echo "Input tips do not have $base as their sole merge base; a different adoption requires a reviewed watermark." >&2
  exit 1
fi

printf 'Base: %s\nROX: %s\nReviewed mirror: %s\nOfficial upstream: %s\n' "$base" "$rox" "$mirror" "$upstream"
plan_and_replay
