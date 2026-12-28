#!/bin/bash
set -euo pipefail

icon_dir="$(\cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
preview_dir="${1:?Pass an output directory outside the source tree}"
output_dir="$(mktemp -d)"
trap 'rm -rf "$output_dir"' EXIT

xcrun actool "$icon_dir/Rox.icon" \
  --compile "$output_dir" \
  --platform macosx \
  --minimum-deployment-target 10.13 \
  --app-icon Rox \
  --output-partial-info-plist "$output_dir/Info.plist" \
  --output-format human-readable-text

# Produce an optional Icon Composer preview outside the shipped ICNS files.
# Keep the hand-maintained Info.plist and universal release icon untouched.
mkdir -p "$preview_dir"
cp "$output_dir/Assets.car" "$output_dir/Rox.icns" "$preview_dir/"
