#!/usr/bin/env bash
# Make and sign one app folder.
# usage: bundle.sh <binary> <app folder> <name> <bundle id> [--dock | --command <binary>] [--watcher <binary>] [--updates <framework>] [--resources <file>...]
#   --dock       the app gets a Dock icon and a menu bar of its own
#   --command    a second program to put in, for Terminal, called as the app is
#                in lower case. The app's own program is then called <name>App:
#                a Mac's disk takes Embargo and embargo for one name.
#   --watcher    the program that macOS keeps alive, called <name>Watcher
#   --updates    Sparkle.framework, with which the app updates itself
#   --resources  every file after it goes into the app's Resources folder;
#                <name>.icns is the app's icon
# EMBARGO_SIGN names the certificate. With "local", the app is signed for this
# Mac only. With nothing, a certificate is used when this Mac has one.
set -euo pipefail

usage() { sed -n '3,11p' "$0" >&2; exit 64; }

[ $# -ge 4 ] || usage
for value in "$1" "$2" "$3" "$4"; do
  case "$value" in "" | -*) usage ;; esac
done
binary="$1" app="$2" name="$3" id="$4"
shift 4
agent=true command= watcher= framework= program="$name"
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
if [ "${1:-}" = --watcher ]; then
  case "${2:-}" in "" | -*) usage ;; esac
  watcher="$2"
  shift 2
fi
if [ "${1:-}" = --updates ]; then
  case "${2:-}" in "" | -*) usage ;; esac
  framework="$2"
  shift 2
fi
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
updates=
if [ -n "$framework" ]; then
  mkdir "$new/Contents/Frameworks"
  ditto "$framework" "$new/Contents/Frameworks/Sparkle.framework"
  # Only an app in Apple's sandbox needs these.
  rm -rf "$new/Contents/Frameworks/Sparkle.framework/XPCServices" \
    "$new/Contents/Frameworks/Sparkle.framework/Versions/B/XPCServices"
  updates="
  <key>SUAllowsAutomaticUpdates</key><true/>
  <key>SUAutomaticallyUpdate</key><true/>
  <key>SUEnableAutomaticChecks</key><true/>
  <key>SUFeedURL</key><string>https://linhvu0711.github.io/embargo/appcast.xml</string>
  <key>SUPublicEDKey</key><string>nNmu6ol/GOp8sa/na+EJCbYANU89ybzQ7e4UkhcD+r4=</string>
  <key>SUVerifyUpdateBeforeExtraction</key><true/>"
fi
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
  <key>NSHighResolutionCapable</key><true/>$updates
</dict>
</plist>
PLIST

# macOS ties the person's permissions to the certificate, so the same one
# signs every build. "-" signs for this Mac only.
case "${EMBARGO_SIGN:-}" in
  local) identity=- ;;
  "") identity="$(bash "$(dirname "$0")/certificate.sh")" || identity=- ;;
  *) identity="$EMBARGO_SIGN" ;;
esac
sign=(codesign --force --sign "$identity") rights=()
if [ "$identity" != - ]; then
  # Apple's scan asks for both. The app may then only ask a browser for its
  # tabs when it says so here.
  sign+=(-o runtime --timestamp)
  rights=(--entitlements "$(dirname "$0")/embargo.entitlements")
fi
# From the inside out: each signature covers the ones in it.
if [ -n "$framework" ]; then
  inside="$new/Contents/Frameworks/Sparkle.framework"
  "${sign[@]}" "$inside/Versions/B/Autoupdate"
  "${sign[@]}" "$inside/Versions/B/Updater.app"
  "${sign[@]}" "$inside"
fi
if [ -n "$command" ]; then
  inside="$new/Contents/MacOS/$(tr '[:upper:]' '[:lower:]' <<< "$name")"
  cp "$command" "$inside"
  "${sign[@]}" --identifier "$id.command" "$inside"
fi
if [ -n "$watcher" ]; then
  inside="$new/Contents/MacOS/${name}Watcher" agents="$new/Contents/Library/LaunchAgents"
  cp "$watcher" "$inside"
  "${sign[@]}" --identifier "$id.watcher" "$inside"
  mkdir -p "$agents"
  # An end that is no failure is the watcher's own, so macOS leaves it.
  cat > "$agents/$id.watcher.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$id.watcher</string>
  <key>BundleProgram</key><string>Contents/MacOS/${name}Watcher</string>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
</dict>
</plist>
PLIST
fi
"${sign[@]}" ${rights[@]+"${rights[@]}"} "$new"

chmod 755 "$new"
rm -rf "$app"
mv "$new" "$app"
