#!/usr/bin/env bash
# Build in the regular project path expected by Tauri. Restore the original
# workspace, user schemes and generated metadata even if generation fails.
set -euo pipefail
case "${1:-}" in
  ios-build-sim|ios-build|ios-dev) ;;
  ios-release)
    # A release must use a separately committed version, never a temporary bump.
    set -- ios-release --no-bump "${@:2}"
    ;;
  *) echo "Expected ios-build-sim, ios-build, ios-dev or ios-release." >&2; exit 2 ;;
esac
command -v xcodegen >/dev/null || { echo "XcodeGen is required." >&2; exit 1; }
just ios-prepare
apple=tauri/src-tauri/gen/apple
mkdir -p "$apple/Externals" "$apple/assets"
backup="$(mktemp -d "$apple/.widget-build.XXXXXXXX")"
metadata=(
  app_iOS/Info.plist app_iOS/app_iOS.entitlements
  NotificationServiceExtension/Info.plist
  ShareExtension/Info.plist ShareExtension/ShareExtension.entitlements
)
for path in "${metadata[@]}"; do
  mkdir -p "$backup/$(dirname "$path")"
  cp -p "$apple/$path" "$backup/$path"
done
restore() {
  if [[ -d "$backup/app.xcodeproj" ]]; then
    if [[ -d "$apple/app.xcodeproj" ]]; then
      mv "$apple/app.xcodeproj" "$backup/generated.xcodeproj"
    fi
    mv "$backup/app.xcodeproj" "$apple/app.xcodeproj"
    for path in "${metadata[@]}"; do
      cp -p "$backup/$path" "$apple/$path"
    done
  fi
  rm -rf "$backup"
}
trap restore EXIT
mv "$apple/app.xcodeproj" "$backup/app.xcodeproj"
xcodegen generate --spec "$apple/project.widgets.yml" --project "$apple"
# Fail before signing if the overlay displaced another target or the app group.
for extension in RoxWidgets ShareExtension NotificationServiceExtension; do
  grep -Fq "$extension.appex in Embed" "$apple/app.xcodeproj/project.pbxproj"
done
for path in "${metadata[@]}"; do
  cp -p "$backup/$path" "$apple/$path"
done
just "$@"
