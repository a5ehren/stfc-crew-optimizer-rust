#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This script only runs on macOS." >&2
  exit 1
fi

package_name="stfc-crew-optimizer-rust"
arm64_target="aarch64-apple-darwin"
x86_64_target="x86_64-apple-darwin"
arm64_binary="target/${arm64_target}/release/${package_name}"
x86_64_binary="target/${x86_64_target}/release/${package_name}"

"$(dirname "$0")/build-macos-universal.sh"

rm -rf dist
dx bundle --platform mac --release

app_bundle="$(find dist -type d -name '*.app' | head -n 1)"
if [[ -z "$app_bundle" ]]; then
  echo "No macOS app bundle found under dist/" >&2
  exit 1
fi

executable_name="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app_bundle/Contents/Info.plist")"

cp "$arm64_binary" "$app_bundle/Contents/MacOS/$executable_name"
chmod +x "$app_bundle/Contents/MacOS/$executable_name"

zip_path="${app_bundle%.app}.zip"
rm -f "$zip_path"
ditto -c -k --sequesterRsrc --keepParent "$app_bundle" "$zip_path"

printf '%s\n' "$zip_path"
