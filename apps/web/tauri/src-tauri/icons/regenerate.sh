#!/bin/bash
set -euo pipefail

icon_dir="$(\cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
node "$icon_dir/regenerate.cjs" "$@"
