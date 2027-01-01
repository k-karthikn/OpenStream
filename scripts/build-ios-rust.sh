#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
workspace="$SRCROOT/../rust"
export CARGO_TARGET_DIR="$workspace/target/ios"
libraries=()

for arch in $ARCHS; do
  case "$PLATFORM_NAME:$arch" in
    iphoneos:arm64) target=aarch64-apple-ios ;;
    iphonesimulator:arm64) target=aarch64-apple-ios-sim ;;
    iphonesimulator:x86_64) target=x86_64-apple-ios ;;
    *) echo "Unsupported iOS architecture: $PLATFORM_NAME:$arch" >&2; exit 1 ;;
  esac
  cargo build --locked --release --manifest-path "$workspace/Cargo.toml" \
    -p openstream-bridge --target "$target"
  libraries+=("$CARGO_TARGET_DIR/$target/release/libopenstream_bridge.a")
done

mkdir -p "$BUILT_PRODUCTS_DIR"
if [ "${#libraries[@]}" -eq 1 ]; then
  cp "${libraries[0]}" "$BUILT_PRODUCTS_DIR/libopenstream_bridge.a"
else
  xcrun lipo -create "${libraries[@]}" -output "$BUILT_PRODUCTS_DIR/libopenstream_bridge.a"
fi
