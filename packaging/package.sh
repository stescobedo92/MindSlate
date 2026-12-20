#!/usr/bin/env bash
set -euo pipefail

name="MindSlate-$PLATFORM-$CPU"
mkdir -p dist
icon=crates/desktop/assets/mindslate.svg
case "$PLATFORM" in
  Windows)
    mkdir -p "$name"
    cp target/release/mindslate.exe "$name/MindSlate.exe"
    cp README.md "$icon" "$name/"
    7z a -tzip "dist/$name.zip" "$name"
    7z t "dist/$name.zip"
    ;;
  Linux)
    mkdir -p "$name"
    cp target/release/mindslate "$name/"
    cp README.md "$icon" "$name/"
    tar -czf "dist/$name.tar.gz" "$name"
    tar -tzf "dist/$name.tar.gz"
    ;;
  macOS)
    app=MindSlate.app/Contents
    mkdir -p "$app/MacOS" "$app/Resources"
    cp target/release/mindslate "$app/MacOS/"
    cp packaging/Info.plist "$app/"
    cp "$icon" "$app/Resources/"
    # Cargo's OUT_DIR includes a profile-dependent fingerprint and package layout.
    iconset=$(find target/release/build -type d -name MindSlate.iconset -print | sed -n '1p')
    if [[ ! -d "$iconset" ]]; then
      echo "Missing MindSlate.iconset in the release build output" >&2
      exit 1
    fi
    iconutil -c icns "$iconset" -o "$app/Resources/MindSlate.icns"
    test -s "$app/Resources/MindSlate.icns"
    plutil -lint "$app/Info.plist"
    codesign --force --sign - MindSlate.app
    codesign --verify --deep --strict MindSlate.app
    ditto -c -k --keepParent MindSlate.app "dist/$name.zip"
    unzip -t "dist/$name.zip"
    ;;
  *) echo "Invalid platform" >&2; exit 2 ;;
esac
