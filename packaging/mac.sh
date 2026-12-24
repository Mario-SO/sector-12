#!/bin/sh
# Build "SECTOR 12.app" for Apple and Intel Macs, and zip it into dist/.
set -eu
cd "$(dirname "$0")/.."

rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin

app="dist/SECTOR 12.app"
rm -rf "$app" dist/sector-12-mac.zip
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp packaging/icon.icns "$app/Contents/Resources/"
lipo -create -output "$app/Contents/MacOS/sector-12" \
    "${CARGO_TARGET_DIR:-target}/aarch64-apple-darwin/release/sector-12" \
    "${CARGO_TARGET_DIR:-target}/x86_64-apple-darwin/release/sector-12"
cp packaging/Info.plist "$app/Contents/Info.plist"
# Only a local signature. Without a paid Apple account, macOS warns whoever downloads it.
codesign --force --sign - "$app"
ditto -c -k --keepParent "$app" dist/sector-12-mac.zip
