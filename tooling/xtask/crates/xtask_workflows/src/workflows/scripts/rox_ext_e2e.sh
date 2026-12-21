set -euo pipefail

# Builds every service and the web app, starts the stack and returns once it
# answers. The two settings below are the channels suite's: an unoptimized
# service needs a larger worker stack on a Soup request, and no test starts an
# agent sandbox, whose image build nothing here caches.
stack_env=$(mktemp)
echo 'RUST_MIN_STACK=16777216' > "$stack_env"
echo 'DEV_DANGEROUS_LOCAL_CONTAINERS=false' >> "$stack_env"

started=$(date +%s)
# The wasm packages the web app imports are built first, without the job's
# RUSTFLAGS, as in the channels suite: a package the wasm cache misses links
# with rust-lld, which refuses the services' mold flag.
(cd apps/web && unset RUSTFLAGS && bun run dev:prepare)
just stack up --no-doppler --instance "$ROX_EXT_E2E_INSTANCE" --traces off --no-computers \
  --env-file "$stack_env"
echo "Local stack up: $(( $(date +%s) - started )) s" | tee -a "$GITHUB_STEP_SUMMARY"

# The personas the suite signs in as (ada, bo, cy, di, gil, hal, nel).
just seed-scenario --instance "$ROX_EXT_E2E_INSTANCE" apply --file seed/scenarios/rox-ext-stage1.json

status=$(just stack status --json --instance "$ROX_EXT_E2E_INSTANCE")
# Assigned before it is exported: `export X=$(...)` hides a failure.
proxy=$(jq -er .proxy_url <<<"$status")
export LOCAL_E2E=true
export LOCAL_E2E_BASE_URL="${proxy%/}/app"
export ROX_HEAD_SHA="$GITHUB_SHA"
# The suite runs in apps/web; its report and traces go where the job uploads them.
export ROX_EVIDENCE_DIR="$PWD/target/rox-ext-e2e/evidence"

started=$(date +%s)
failed=0
# perf-benchmark and stage1-passwords stay manual until they have thresholds.
(cd apps/web && just test-rox-ext-browser catalog-50-matrix chains-and-ui) || failed=1
echo "Extensions suite: $(( $(date +%s) - started )) s" | tee -a "$GITHUB_STEP_SUMMARY"
exit "$failed"
