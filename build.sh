#!/bin/bash
# Builds Tonic.app into dist/.   ./build.sh            build only
#                                 ./build.sh --install  build, then install to /Applications
set -euo pipefail
INSTALL=0
for a in "$@"; do
  case "$a" in
    --install) INSTALL=1 ;;
    *) echo "unknown option: $a (try --install)"; exit 2 ;;
  esac
done
source "$HOME/.cargo/env"
cd "$(dirname "$0")"
cargo build --release
APP=dist/Tonic.app
rm -rf "$APP" build_icon
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" build_icon/Tonic.iconset
cp target/release/Tonic "$APP/Contents/MacOS/Tonic"
mkdir -p assets
./target/release/make_icon assets/icon_1024.png
cp assets/icon_1024.png build_icon/icon_1024.png
for s in 16 32 128 256 512; do
  sips -z $s $s build_icon/icon_1024.png --out build_icon/Tonic.iconset/icon_${s}x${s}.png >/dev/null
  d=$((s*2))
  sips -z $d $d build_icon/icon_1024.png --out build_icon/Tonic.iconset/icon_${s}x${s}@2x.png >/dev/null
done
iconutil -c icns build_icon/Tonic.iconset -o "$APP/Contents/Resources/Tonic.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Tonic</string>
<key>CFBundleDisplayName</key><string>Tonic</string>
<key>CFBundleIdentifier</key><string>com.local.tonic</string>
<key>CFBundleExecutable</key><string>Tonic</string>
<key>CFBundleIconFile</key><string>Tonic</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Tonic listens to your singing in SING mode to show how close each note is. Audio stays on this Mac and is never recorded.</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
codesign --force --deep -s - "$APP"
rm -rf build_icon
echo "Built $APP"

if [ "$INSTALL" = 1 ]; then
  DEST=/Applications
  if ! { mkdir -p "$DEST" && [ -w "$DEST" ]; }; then
    DEST="$HOME/Applications"
    mkdir -p "$DEST"
    echo "/Applications is not writable, using $DEST"
  fi
  # quit a running copy so the binary can be replaced
  osascript -e 'tell application "Tonic" to quit' >/dev/null 2>&1 || true
  rm -rf "$DEST/Tonic.app"
  cp -R "$APP" "$DEST/Tonic.app"
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$DEST/Tonic.app"
  touch "$DEST/Tonic.app"
  echo "Installed $DEST/Tonic.app"
  echo "Open it once: it asks for notification permission and installs the 9 PM reminder agent."
fi
