#!/usr/bin/env bash
# Make and sign one app folder.
# usage: bundle.sh <binary> <app folder> <name> <bundle id> [--dock | --command <binary>]
#   --dock     the app gets a Dock icon and a menu bar of its own
#   --command  a second program to put in, for Terminal, called as the app is
#              in lower case. The app's own program is then called <name>App:
#              a Mac's disk takes Embargo and embargo for one name.
# EMBARGO_SIGN=local signs for this Mac only, also when a certificate is there.
set -euo pipefail

usage() { sed -n '3,7p' "$0" >&2; exit 64; }

agent=true command=
case "$#,${5:-}" in
  4,) ;;
  5,--dock) agent=false ;;
  6,--command) command="$6" ;;
  *) usage ;;
esac
for value in "${@:1:4}" "${6-none}"; do
  case "$value" in "" | -*) usage ;; esac
done
binary="$1" app="$2" name="$3" id="$4"
program="$name"
[ -z "$command" ] || program="${name}App"

mkdir -p "$(dirname "$app")"
new="$(mktemp -d "$(dirname "$app")/bundle.XXXXXX")"
trap 'rm -rf "$new"' EXIT
mkdir -p "$new/Contents/MacOS"
cp "$binary" "$new/Contents/MacOS/$program"
# The version number is typed in here until #11.
cat > "$new/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>$program</string>
  <key>CFBundleIdentifier</key><string>$id</string>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.0.1</string>
  <key>CFBundleVersion</key><string>1</string>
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
