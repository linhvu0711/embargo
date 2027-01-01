#!/usr/bin/env bash
# Make a release, or offer one to more people. Prints the release's address.
# README.md says what the Mac that runs it needs.
# usage: release.sh <version> --beta | --everyone
#   --beta      build, sign and publish this version for people on the beta
#   --everyone  offer a version that is on the beta to everyone
# EMBARGO_NOTARY_PROFILE names the login for Apple's scan in the Keychain, and
# is "embargo" when left out.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() { sed -n '4,6p' scripts/release.sh >&2; exit 64; }
[ $# -eq 2 ] || usage
version="$1" tag="v$1"
case "$2" in --beta | --everyone) for="$2" ;; *) usage ;; esac

repo=linhvu0711/embargo
release="https://github.com/$repo/releases"
list_address=https://linhvu0711.github.io/embargo/appcast.xml
profile="${EMBARGO_NOTARY_PROFILE:-embargo}"
work="$PWD/target/release-$version"
pages="$work/pages" list="$work/pages/appcast.xml" volume="$work/volume"
dmg="$work/Embargo-$version.dmg"

# What the tools say goes to stderr. Only the release's address is a result.
exec 3>&1 1>&2

stop() { echo "release.sh: $*"; exit 1; }

# A release that is on GitHub and not in the list was offered to nobody.
offered=true
take_away() {
  gh release delete "$tag" --repo "$repo" --yes || true
  if git ls-remote --exit-code origin "refs/tags/$tag" > /dev/null; then
    git push --quiet origin ":refs/tags/$tag" || true
  fi
}
leave() {
  hdiutil detach -quiet "$volume" 2> /dev/null || true
  if [ "$offered" = false ]; then
    # The push may have landed just before the run broke off.
    if ! git fetch --quiet origin gh-pages; then
      echo "release.sh: GitHub can't be reached, so the release $version stays as it is. Run this again"
    elif git show FETCH_HEAD:appcast.xml > "$list" && grep -qxF "$version" <<< "$(appcast versions)"; then
      echo "release.sh: the list offers $version already, so its release stays"
    else
      echo "release.sh: taking the release $version away again"
      take_away
    fi
  fi
  git worktree remove --force "$pages" 2> /dev/null || true
}
trap leave EXIT
trap 'exit 130' HUP INT TERM

# appcast <task> [version]
#   versions  every version in the list
#   public    the ones that everyone gets
#   signed    whether our key signed this version
#   open      offer this version to everyone
appcast() {
  osascript -l JavaScript - "$list" "$@" <<'JS'
function run([path, task, version]) {
  const PRESERVE_CDATA = 1 << 24, PRESERVE_SPACE = 1 << 25;
  const text = $.NSData.dataWithContentsOfFile(path);
  const list = $.NSXMLDocument.alloc.initWithDataOptionsError(text, PRESERVE_CDATA | PRESERVE_SPACE, null);
  if (list.isNil()) throw new Error('the list of updates is not XML');
  const all = (node, name) => node.nodesForXPathError(`*[name()="${name}"]`, null).js;
  const number = (item) => ObjC.unwrap(all(item, 'sparkle:version')[0].stringValue);
  const channels = (item) => all(item, 'sparkle:channel');
  const items = list.nodesForXPathError('/rss/channel/item', null).js;
  const item = items.find((item) => number(item) === version);
  switch (task) {
    case 'versions': return items.map(number).join('\n');
    case 'public': return items.filter((item) => !channels(item).length).map(number).join('\n');
    case 'signed': return item.nodesForXPathError('enclosure/@*[name()="sparkle:edSignature"]', null).js.length > 0;
    case 'open':
      channels(item).forEach((channel) => channel.detach);
      if (!list.XMLDataWithOptions(PRESERVE_CDATA | PRESERVE_SPACE).writeToFileAtomically(path, true))
        throw new Error('the list of updates was not written');
  }
}
JS
}

# Whether the first version is newer than the second.
is_newer() {
  local a b n
  IFS=. read -r -a a <<< "$1"
  IFS=. read -r -a b <<< "$2"
  for n in 0 1 2; do
    [ "${a[n]}" -eq "${b[n]}" ] || { [ "${a[n]}" -gt "${b[n]}" ]; return; }
  done
  return 1
}

# The web page takes a push after a minute or so, and hands out older copies
# for up to 10 minutes more.
is_live() { curl -fsSL "$list_address" | cmp -s - "$list" || { sleep 5; return 1; }; }

offer() {
  bash scripts/push-pages.sh "$pages" "$1"
  offered=true
  echo "release.sh: waiting for the web page to take the new list, for up to 15 minutes"
  export -f is_live
  export list_address list
  bash scripts/wait-for.sh 900 "the new list at $list_address, which is on its way" bash -c is_live
  echo "$release/tag/$tag" >&3
}

[[ "$version" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] \
  || stop "a version is three numbers, as 1.2.0, and \"$version\" is not"

hdiutil detach -quiet "$volume" 2> /dev/null || true
rm -rf "$work"
git worktree prune
mkdir -p "$work"
git fetch --quiet --tags --force origin || stop "GitHub can't be reached"
git fetch --quiet origin gh-pages || stop "the branch gh-pages can't be fetched. If it isn't on GitHub yet, scripts/publish-site.sh makes it"
git worktree add --quiet --detach "$pages" FETCH_HEAD
versions="" public=""
if [ -f "$list" ]; then
  versions="$(appcast versions)"
  public="$(appcast public)"
fi

if [ "$for" = --everyone ]; then
  grep -qxF "$version" <<< "$versions" || stop "$version is not on the beta"
  if grep -qxF "$version" <<< "$public"; then
    echo "release.sh: everyone has $version already"
    echo "$release/tag/$tag" >&3
    exit 0
  fi
  for old in $public; do
    is_newer "$version" "$old" || stop "everyone has $old, and $version is not newer"
  done
  gh release edit "$tag" --repo "$repo" --prerelease=false --latest
  appcast open "$version"
  offer "feat: offer $version to everyone"
  exit 0
fi

written="$(cargo pkgid --locked -p embargo-app)"
written="${written##*[#@]}"
[ "$written" = "$version" ] || stop "Cargo.toml says $written, not $version"
[ -z "$(git status --porcelain)" ] || stop "there are changes that are not committed"
[ -n "$(git branch --remotes --contains HEAD)" ] || stop "this commit is not on GitHub"
for old in $versions; do
  is_newer "$version" "$old" || stop "$old is out, and $version is not newer"
done
[ -f "crates/engine/released/$version.json" ] \
  || stop "crates/engine/released/$version.json is not there. README.md says how to make it"
for old in $versions; do
  git diff --quiet "v$old" HEAD -- "crates/engine/released/$old.json" \
    || stop "crates/engine/released/$old.json is not what $old saves any more"
done
certificate="$(bash scripts/certificate.sh)" || exit 1
xcrun notarytool history --keychain-profile "$profile" > /dev/null \
  || stop "Apple's scan takes no login from the Keychain profile \"$profile\""
if gh release view "$tag" --repo "$repo" > /dev/null 2>&1; then
  echo "release.sh: $version is on GitHub and was offered to nobody, so it goes first"
  take_away
fi

EMBARGO_SIGN="$certificate" bash scripts/build-app.sh
app="$work/disk/Embargo.app"
mkdir -p "$work/disk"
ditto target/Embargo.app "$app"

open_disk() { hdiutil attach -quiet -nobrowse -readonly -mountpoint "$volume" "$1"; }
close_disk() { hdiutil detach -quiet "$volume"; }

last=""
for old in $versions; do
  if [ -z "$last" ] || is_newer "$old" "$last"; then last="$old"; fi
done
if [ -n "$last" ]; then
  # macOS ties the person's permissions to the ID and the certificate.
  gh release download "v$last" --repo "$repo" --pattern "Embargo-$last.dmg" --dir "$work/last"
  open_disk "$work/last/Embargo-$last.dmg"
  same="$(codesign --display --requirements - "$volume/Embargo.app" 2> /dev/null | sed -n 's/^designated => //p')"
  close_disk
  [ -n "$same" ] || stop "Embargo $last doesn't say who signed it"
  codesign --verify -R="$same" "$app" \
    || stop "the ID or the certificate of the app differs from Embargo $last"
fi

# Apple's scan. Says what Apple found when the answer is no.
scan() {
  local answer status
  answer="$(xcrun notarytool submit "$1" --keychain-profile "$profile" --wait --output-format json)" || true
  status="$(jq -r .status <<< "$answer" 2> /dev/null)" || true
  if [ "$status" != Accepted ]; then
    xcrun notarytool log "$(jq -r .id <<< "$answer" 2> /dev/null)" --keychain-profile "$profile" || true
    stop "Apple's scan of $(basename "$1") failed: ${status:-no answer}"
  fi
}

ditto -c -k --keepParent "$app" "$work/Embargo.zip"
scan "$work/Embargo.zip"
xcrun stapler staple "$app"
ln -s /Applications "$work/disk/Applications"
hdiutil create -quiet -volname Embargo -srcfolder "$work/disk" -format UDZO "$dmg"
codesign --force --sign "$certificate" --timestamp "$dmg"
scan "$dmg"
xcrun stapler staple "$dmg"

open_disk "$dmg"
spctl --assess --type execute "$volume/Embargo.app" || stop "macOS would not open the app in the DMG"
xcrun stapler validate "$volume/Embargo.app"
close_disk

mkdir "$work/update"
cp "$dmg" "$work/update/"
sparkle="$(bash scripts/sparkle.sh)"
"$sparkle/bin/generate_appcast" --channel beta --versions "$version" \
  --maximum-versions 0 --maximum-deltas 0 \
  --download-url-prefix "$release/download/$tag/" -o "$list" "$work/update"
# With another key than the app's, generate_appcast only warns.
[ "$(appcast signed "$version")" = true ] || stop "the update key did not sign $version"

cp "$dmg" "$work/Embargo.dmg"
offered=false
gh release create "$tag" --repo "$repo" --draft --prerelease --generate-notes \
  --title "Embargo $version" --target "$(git rev-parse HEAD)" "$dmg" "$work/Embargo.dmg" \
  || stop "the release was not uploaded"
gh release edit "$tag" --repo "$repo" --draft=false
offer "feat: offer $version on the beta"
