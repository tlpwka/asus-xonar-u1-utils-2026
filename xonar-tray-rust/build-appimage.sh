#!/bin/sh
# Build the release binary and wrap it in an AppImage.
# Needs: cargo (rustup.rs) and appimagetool (https://github.com/AppImage/appimagetool/releases)
set -eu
cd "$(dirname "$0")"

cargo build --release

rm -rf AppDir
mkdir -p AppDir/usr/bin
cp target/release/xonar-tray AppDir/usr/bin/xonar-tray
cp packaging/xonar-tray.desktop AppDir/xonar-tray.desktop
cp packaging/xonar-tray.svg AppDir/xonar-tray.svg
ln -s usr/bin/xonar-tray AppDir/AppRun

if ! command -v appimagetool >/dev/null 2>&1; then
    echo "appimagetool not found. Download the AppImage from the link above," >&2
    echo "make it executable and put it in your PATH (or run: ./appimagetool-x86_64.AppImage AppDir XonarTray-x86_64.AppImage)." >&2
    exit 1
fi

ARCH="$(uname -m)" appimagetool AppDir "XonarTray-$(uname -m).AppImage"
echo "Built XonarTray-$(uname -m).AppImage"
