#!/usr/bin/env bash
# Run the full 5-part Rox integrity suite (brand, third-party URLs/trackers,
# media assets & logos, Rox downstream patches, and Russian localization).
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
exec python3 "$ROOT_DIR/tooling/rox_verify/test_rox_integrity.py" --root "$ROOT_DIR" "$@"
