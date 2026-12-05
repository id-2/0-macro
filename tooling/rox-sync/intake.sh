#!/usr/bin/env bash
set -euo pipefail

usage() {
  echo 'Usage: bash intake.sh --output NEW.json [--skip-no-upstream]' >&2
  exit 1
}

[[ $# -ge 2 && "$1" == --output && -n "$2" ]] || usage
output="$2"
shift 2
skip_no_upstream=false
if (( $# )); then
  [[ $# == 1 && "$1" == --skip-no-upstream ]] || usage
  skip_no_upstream=true
fi
if [[ -e "$output" || -L "$output" ]]; then
  echo 'The output path already exists.' >&2
  exit 1
fi

toolbox="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
scratch="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/rox-sync.XXXXXXXX")"
trap 'rm -rf -- "$scratch"' EXIT
repo="$scratch/inputs.git"

# Use only anonymous HTTPS and keep both inputs as Git data, never checked-out code.
git_clean() {
  env -i PATH="$PATH" HOME="$scratch" XDG_CONFIG_HOME="$scratch" \
    GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_NO_REPLACE_OBJECTS=1 \
    GIT_ASKPASS=/bin/false GIT_TERMINAL_PROMPT=0 git \
    -c credential.helper= -c http.extraHeader= -c http.followRedirects=false \
    -c protocol.allow=never -c protocol.https.allow=always "$@"
}
git_clean init --quiet --bare --template= "$repo"
git_clean -C "$repo" fetch --filter=blob:none --no-tags --no-recurse-submodules \
  https://github.com/id-2/0-macro.git \
  refs/heads/rox/work:refs/rox-sync/rox refs/heads/upstream/main:refs/rox-sync/mirror
git_clean -C "$repo" fetch --filter=blob:none --no-tags --no-recurse-submodules \
  https://github.com/macro-inc/macro.git refs/heads/main:refs/rox-sync/upstream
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
if [[ "$skip_no_upstream" == true && "$upstream" == "$base" ]]; then
  echo 'Official upstream is already at the accepted base; no new plan.'
  exit 0
fi

status=0
python3 -I -B "$toolbox/sync.py" plan --repo "$repo" \
  --base "$base" --rox "$rox" --upstream "$upstream" --output "$output" || status=$?
if (( status == 0 )) && [[ ! -f "$output" ]]; then
  echo 'The planner returned success without writing the plan.' >&2
  exit 1
fi
exit "$status"
