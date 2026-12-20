#!/usr/bin/env bash
# Turnkey WORKER_CMD runner delegating isolated worktree tasks to a multi-turn coding agent CLI.
set -euo pipefail

TMP_WORK_DIR=""
PARKED_SPEC_ORIG=""

log_err() {
  local msg="$1"
  printf 'run-agent-worker: %s\n' "$msg" >&2
  return 0
}

cleanup() {
  if [[ -n "$TMP_WORK_DIR" && -d "$TMP_WORK_DIR" ]]; then
    if [[ -n "$PARKED_SPEC_ORIG" && -f "$TMP_WORK_DIR/parked-spec" && ! -e "$PARKED_SPEC_ORIG" ]]; then
      mv "$TMP_WORK_DIR/parked-spec" "$PARKED_SPEC_ORIG" 2>/dev/null || true
    fi
    rm -rf "$TMP_WORK_DIR"
  fi
  return 0
}
trap cleanup EXIT

is_path_inside_dir() {
  local dir_real="$1"
  local candidate="$2"
  local parent_dir=""
  local parent_real=""

  parent_dir="$(dirname "$candidate")"
  if [[ ! -d "$parent_dir" ]]; then
    return 1
  fi
  parent_real="$(cd "$parent_dir" && pwd -P)"
  if [[ "$parent_real" == "$dir_real" || "$parent_real" == "$dir_real/"* ]]; then
    return 0
  fi
  return 1
}

build_prompt_file() {
  local spec_path="$1"
  local prompt_path="$2"
  local linear_id="${LINEAR_IDENTIFIER:-}"
  local gh_issue="${GITHUB_ISSUE_NUMBER:-}"
  local branch_name="${BRANCH_NAME:-}"

  {
    printf 'You are an autonomous software engineer executing a scoped repository task inside an isolated git worktree.\n'
    printf 'Metadata: Linear=%s GitHubIssue=%s Branch=%s\n\n' "${linear_id:-none}" "${gh_issue:-none}" "${branch_name:-none}"
    printf 'Mandatory constraints:\n'
    printf -- '- Inspect the real repository files before making minimal, root-cause edits.\n'
    printf -- '- Modify only valid workspace directories (crates/, services/, apps/, packages/, tooling/, infra/, checks/, rules/, docs/, scripts/, postmortems/, extensions/, .agents/, .github/) or existing tracked root files.\n'
    printf -- '- Never create hallucinated non-workspace top-level stub directories (such as src/).\n'
    printf -- '- Do not run git commit or git push; leave changes in the working tree for worker verification.\n'
    printf -- '- Never introduce secrets, personal data, local workstation paths, private IPs, or legacy brand tokens.\n\n'
    printf 'Task specification:\n\n'
    cat "$spec_path"
  } >"$prompt_path"
  return 0
}

run_agent_cli() {
  local worktree_dir="$1"
  local prompt_file="$2"
  local agent_out_file="$3"
  local last_msg_file="$4"
  local agent_cli="${ROX_WORKER_AGENT_CLI:-codex}"

  export ROX_AGENT_PROMPT_FILE="$prompt_file"

  if [[ -z "$agent_cli" || "$agent_cli" == "codex" ]]; then
    if ! command -v codex >/dev/null 2>&1; then
      log_err "codex CLI not found on PATH; install codex or set ROX_WORKER_AGENT_CLI"
      return 1
    fi

    local codex_help=""
    local codex_auto_flag="--full-auto"
    local -a codex_args=("exec")
    codex_help="$(codex exec --help 2>&1 || true)"
    if [[ "$codex_help" != *"--full-auto"* && "$codex_help" == *"--approve-for-me"* ]]; then
      codex_auto_flag="--approve-for-me"
    fi
    codex_args+=("$codex_auto_flag")
    if [[ "$codex_help" == *"--cd"* ]]; then
      codex_args+=("-C" "$worktree_dir")
    fi
    if [[ "$codex_help" == *"--output-last-message"* ]]; then
      codex_args+=("-o" "$last_msg_file")
    fi
    codex_args+=("-")

    if ! (
      cd "$worktree_dir"
      codex "${codex_args[@]}" <"$prompt_file"
    ) >"$agent_out_file" 2>&1; then
      cat "$agent_out_file" >&2
      log_err "codex exec exited non-zero"
      return 1
    fi
    cat "$agent_out_file"
    return 0
  fi

  local stdin_file="${TMP_WORK_DIR}/prompt-stdin.md"
  cp "$prompt_file" "$stdin_file"

  if [[ -x "$agent_cli" ]]; then
    if ! (
      cd "$worktree_dir"
      "$agent_cli" "$prompt_file" <"$stdin_file"
    ) >"$agent_out_file" 2>&1; then
      cat "$agent_out_file" >&2
      log_err "Agent executable exited non-zero: $agent_cli"
      return 1
    fi
    cat "$agent_out_file"
    return 0
  fi

  local cmd_str="$agent_cli"
  cmd_str="${cmd_str//\{task_spec_file\}/${TASK_SPEC_FILE}}"
  cmd_str="${cmd_str//\{prompt_file\}/${ROX_AGENT_PROMPT_FILE}}"
  cmd_str="${cmd_str//\{worktree_dir\}/${WORKTREE_DIR}}"
  cmd_str="${cmd_str//\{results_json_path\}/${RESULTS_JSON_PATH}}"

  if ! (
    cd "$worktree_dir"
    bash -c "$cmd_str" _ "$prompt_file" <"$stdin_file"
  ) >"$agent_out_file" 2>&1; then
    cat "$agent_out_file" >&2
    log_err "Configured ROX_WORKER_AGENT_CLI exited non-zero"
    return 1
  fi
  cat "$agent_out_file"
  return 0
}

write_results_json() {
  local results_path="$1"
  local parked_results="$2"
  local last_msg_file="$3"
  local agent_out_file="$4"
  local spec_copy="$5"
  local worktree_dir="$6"

  python3 - "$results_path" "$parked_results" "$last_msg_file" "$agent_out_file" "$spec_copy" "$worktree_dir" <<'PY'
import json
import subprocess
import sys
from pathlib import Path

results_path = Path(sys.argv[1])
parked_results = Path(sys.argv[2])
last_msg_file = Path(sys.argv[3])
agent_out_file = Path(sys.argv[4])
spec_copy = Path(sys.argv[5])
worktree_dir = Path(sys.argv[6])

summary = ""

for existing in (parked_results, results_path):
    if existing.is_file():
        try:
            payload = json.loads(existing.read_text(encoding="utf-8"))
            if isinstance(payload, dict) and isinstance(payload.get("summary"), str) and payload["summary"].strip():
                summary = payload["summary"].strip()
                break
        except Exception:
            pass

if not summary and last_msg_file.is_file():
    lines = [ln.strip() for ln in last_msg_file.read_text(encoding="utf-8", errors="replace").splitlines() if ln.strip()]
    if lines:
        summary = lines[0][:200]

if not summary and agent_out_file.is_file():
    lines = [ln.strip() for ln in agent_out_file.read_text(encoding="utf-8", errors="replace").splitlines() if ln.strip()]
    if lines:
        summary = lines[-1][:200]

if not summary and spec_copy.is_file():
    for ln in spec_copy.read_text(encoding="utf-8", errors="replace").splitlines():
        cleaned = ln.lstrip("#").strip()
        if cleaned:
            summary = cleaned[:200]
            break

if not summary:
    proc = subprocess.run(
        ["git", "-C", str(worktree_dir), "status", "--porcelain=v1", "--untracked-files=all"],
        text=True,
        capture_output=True,
        check=False,
    )
    count = len([ln for ln in proc.stdout.splitlines() if ln.strip()])
    summary = f"Implemented worktree changes across {count} file(s)"

results_path.parent.mkdir(parents=True, exist_ok=True)
results_path.write_text(json.dumps({"summary": summary}, ensure_ascii=False) + "\n", encoding="utf-8")
PY
  return 0
}

main() {
  local worktree_dir="${WORKTREE_DIR:-}"
  local task_spec_file="${TASK_SPEC_FILE:-}"
  local results_json_path="${RESULTS_JSON_PATH:-}"

  if [[ -z "$worktree_dir" || ! -d "$worktree_dir" ]]; then
    log_err "WORKTREE_DIR must point to an existing git worktree directory"
    return 1
  fi
  if [[ -z "$task_spec_file" || ! -f "$task_spec_file" ]]; then
    log_err "TASK_SPEC_FILE must point to an existing task specification file"
    return 1
  fi
  if [[ -z "$results_json_path" ]]; then
    results_json_path="$worktree_dir/.rox-task-result.json"
  fi

  export WORKTREE_DIR="$worktree_dir"
  export TASK_SPEC_FILE="$task_spec_file"
  export RESULTS_JSON_PATH="$results_json_path"
  export LINEAR_IDENTIFIER="${LINEAR_IDENTIFIER:-}"
  export GITHUB_ISSUE_NUMBER="${GITHUB_ISSUE_NUMBER:-}"
  export BRANCH_NAME="${BRANCH_NAME:-}"

  TMP_WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/rox-agent-worker.XXXXXX")"
  local spec_copy="$TMP_WORK_DIR/task-spec.md"
  local prompt_file="$TMP_WORK_DIR/prompt.md"
  local agent_out_file="$TMP_WORK_DIR/agent-output.log"
  local last_msg_file="$TMP_WORK_DIR/last-message.txt"
  local parked_results="$TMP_WORK_DIR/parked-results.json"

  cp "$task_spec_file" "$spec_copy"
  build_prompt_file "$spec_copy" "$prompt_file"

  run_agent_cli "$worktree_dir" "$prompt_file" "$agent_out_file" "$last_msg_file"

  local worktree_real=""
  worktree_real="$(cd "$worktree_dir" && pwd -P)"
  if [[ -f "$task_spec_file" ]] && is_path_inside_dir "$worktree_real" "$task_spec_file"; then
    PARKED_SPEC_ORIG="$task_spec_file"
    mv "$task_spec_file" "$TMP_WORK_DIR/parked-spec"
  fi
  if [[ -f "$results_json_path" ]] && is_path_inside_dir "$worktree_real" "$results_json_path"; then
    mv "$results_json_path" "$parked_results"
  fi

  local porcelain=""
  porcelain="$(git -C "$worktree_dir" status --porcelain=v1 --untracked-files=all)"
  if [[ -z "$porcelain" ]]; then
    log_err "Agent finished without modifying any repository files"
    return 1
  fi

  if [[ -f "$worktree_dir/scripts/check-old-brand.sh" ]]; then
    (
      cd "$worktree_dir"
      bash scripts/check-old-brand.sh
    )
  fi

  if [[ -f "$worktree_dir/tooling/pii/scan.py" ]]; then
    (
      cd "$worktree_dir"
      python3 tooling/pii/scan.py --skip-gitleaks --changed
    )
  fi

  if [[ -n "$PARKED_SPEC_ORIG" && -f "$TMP_WORK_DIR/parked-spec" ]]; then
    mv "$TMP_WORK_DIR/parked-spec" "$PARKED_SPEC_ORIG"
    PARKED_SPEC_ORIG=""
  fi

  write_results_json "$results_json_path" "$parked_results" "$last_msg_file" "$agent_out_file" "$spec_copy" "$worktree_dir"
  return 0
}

main "$@"
