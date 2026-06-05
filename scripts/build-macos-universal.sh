#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This script only runs on macOS." >&2
  exit 1
fi

package_name="stfc-crew-optimizer-rust"
deployment_target="13.5"
arm64_target="aarch64-apple-darwin"
x86_64_target="x86_64-apple-darwin"
arm64_binary="target/${arm64_target}/release/${package_name}"
x86_64_binary="target/${x86_64_target}/release/${package_name}"
merged_binary="${arm64_binary}.universal"

MACOSX_DEPLOYMENT_TARGET="$deployment_target" cargo build --release --target "$arm64_target"
MACOSX_DEPLOYMENT_TARGET="$deployment_target" cargo build --release --target "$x86_64_target"

lipo -create -output "$merged_binary" "$arm64_binary" "$x86_64_binary"
mv "$merged_binary" "$arm64_binary"

file "$arm64_binary"
