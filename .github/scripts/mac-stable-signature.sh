#!/usr/bin/env bash
# Signs the app inside a Mac .dmg again, ad hoc, with a rule that names the app and not its code.
#
# The release is ad-hoc signed, and an ad-hoc app's rule is "these exact code hashes". macOS ties
# the Screen Recording permission to that rule, so each new version, with a new hash, lost the
# permission the owner had given the last one. The rule used here, `identifier "<identifier>"`,
# is the same for every version, so the permission stays across an update.
#
# Usage: mac-stable-signature.sh <input.dmg> <identifier> <output.dmg>
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <input.dmg> <identifier> <output.dmg>" >&2
  exit 2
fi
input="$1"
identifier="$2"
output="$3"

work="$(mktemp -d)"
mount="$work/mount"
mkdir "$mount"
mounted=false

detach() {
  "$mounted" || return 0
  # The disk can stay busy for a moment after codesign (seen on a Mac); try again, then force.
  for _ in 1 2 3 4 5; do
    if hdiutil detach "$mount" -quiet 2>/dev/null; then
      mounted=false
      return 0
    fi
    sleep 2
  done
  hdiutil detach "$mount" -force -quiet
  mounted=false
}
trap 'detach; rm -rf "$work"' EXIT

# A compressed image is read only: copy it to one that can be written.
hdiutil convert "$input" -format UDRW -o "$work/rw.dmg" -quiet
# The image is made to fit its files, and `codesign` writes a new copy of the program beside the
# old one: with no room it stops with "internal error in Code Signing subsystem" (0.8.0).
hdiutil resize -size "$(($(stat -f%z "$work/rw.dmg") / 1048576 + 200))m" "$work/rw.dmg"
hdiutil attach "$work/rw.dmg" -mountpoint "$mount" -nobrowse -noverify -quiet
mounted=true
df -h "$mount"

apps=("$mount"/*.app)
if [ "${#apps[@]}" -ne 1 ] || [ ! -d "${apps[0]}" ]; then
  echo "expected exactly one .app in $input" >&2
  exit 1
fi
app="${apps[0]}"

# `--options runtime` keeps the hardened runtime that Tauri signs with and that `--force` would
# drop (0.7.3 lost it).
codesign --force --deep --options runtime --sign - -r="designated => identifier \"$identifier\"" "$app"
codesign --verify --deep --strict "$app"
# Say what was signed, and stop if it is not the rule that was meant, or lacks the runtime.
requirement="$(codesign -d -r- "$app" 2>&1 | grep '^designated' || true)"
echo "$requirement"
if [ "$requirement" != "designated => identifier \"$identifier\"" ]; then
  echo "the app's rule is not the one asked for" >&2
  exit 1
fi
flags="$(codesign -dv "$app" 2>&1 | grep -o 'flags=[^ ]*' || true)"
echo "$flags"
case "$flags" in
  *runtime*) ;;
  *)
    echo "the app lost the hardened runtime" >&2
    exit 1
    ;;
esac

detach
hdiutil convert "$work/rw.dmg" -format UDZO -o "$output" -quiet
