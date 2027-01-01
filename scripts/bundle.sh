#!/usr/bin/env bash
# Make and sign one app folder.
# usage: bundle.sh <binary> <app folder> <name> <bundle id> [--dock | --command <binary>] [--resources <file>...]
#   --dock       the app gets a Dock icon and a menu bar of its own
#   --command    a second program to put in, for Terminal, called as the app is
#                in lower case. The app's own program is then called <name>App:
#                a Mac's disk takes Embargo and embargo for one name.
#   --resources  every file after it goes into the app's Resources folder;
#                <name>.icns is the app's icon
# EMBARGO_SIGN=local signs for this Mac only, also when a certificate is there.
set -euo pipefail

usage() { sed -n '3,9p' "$0" >&2; exit 64; }

[ $# -ge 4 ] || usage
for value in "$1" "$2" "$3" "$4"; do
  case "$value" in "" | -*) usage ;; esac
done
binary="$1" app="$2" name="$3" id="$4"
shift 4
agent=true command= program="$name"
case "${1:-}" in
  --dock)
    agent=false
    shift
    ;;
  --command)
    case "${2:-}" in "" | -*) usage ;; esac
    command="$2" program="${name}App"
    shift 2
    ;;
esac
if [ $# -gt 0 ]; then
  [ "$1" = --resources ] && [ $# -gt 1 ] || usage
  shift
fi
for value in "$@"; do
  case "$value" in "" | -*) usage ;; esac
done

mkdir -p "$(dirname "$app")"
new="$(mktemp -d "$(dirname "$app")/bundle.XXXXXX")"
trap 'rm -rf "$new"' EXIT
mkdir -p "$new/Contents/MacOS"
cp "$binary" "$new/Contents/MacOS/$program"
if [ $# -gt 0 ]; then
  mkdir "$new/Contents/Resources"
  cp "$@" "$new/Contents/Resources/"
fi
version="$(cargo pkgid --locked -p embargo-app)"
version="${version##*[#@]}"
cat > "$new/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>$program</string>
  <key>CFBundleIconFile</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>$id</string>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>LSUIElement</key><$agent/>
  <key>NSAppleEventsUsageDescription</key><string>Embargo looks at the open tabs to block the sites on your list.</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# macOS ties the person's permissions to the certificate, so the same one
# signs every build. "-" signs for this Mac only.
identity=-
if [ "${EMBARGO_SIGN:-}" != local ]; then
  found="$(security find-identity -v -p codesigning | awk '/Developer ID Application/ { print $2; exit }')"
  identity="${found:--}"
fi
if [ -n "$command" ]; then
  inside="$new/Contents/MacOS/$(tr '[:upper:]' '[:lower:]' <<< "$name")"
  cp "$command" "$inside"
  codesign --force --sign "$identity" --identifier "$id.command" "$inside"
fi
codesign --force --sign "$identity" "$new"

chmod 755 "$new"
rm -rf "$app"
mv "$new" "$app"
