#!/usr/bin/env bash
# Packs a signed Noforgetti.app for people to download: a disk image to drag it from, and a zip for the app's own updates.
#
#   scripts/mac-package.sh <Noforgetti.app> <output folder> [version]
#
# With $NOFORGETTI_SIGN_IDENTITY ("Developer ID Application: …") the disk image is signed, too. With $NOFORGETTI_NOTARY_KEY
# (path of the App Store Connect key, .p8), $NOFORGETTI_NOTARY_KEY_ID and $NOFORGETTI_NOTARY_ISSUER Apple looks at the app
# and the image first, and its ticket is attached to both, so they open on a Mac without a connection. Without them the
# files are for tests: macOS refuses to open them on any other Mac.
#
# With NOFORGETTI_OFFLINE_PACKAGE=1 it also makes <name>-offline.zip for a Mac without internet: the app and, beside it, the
# models. They come from $NOFORGETTI_MODELS_DIR or are downloaded (about 1.3 GB).
set -euo pipefail
app="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
mkdir -p "$2"; out="$(cd "$2" && pwd)"
version="${3:-$(sed -n 's/^version = "\(.*\)"$/\1/p' "$(dirname "$0")/../Cargo.toml" | head -n 1)}"
name="Noforgetti-$version-mac"
work="$(mktemp -d "${TMPDIR:-/tmp}/noforgetti-package.XXXXXX")"
trap 'rm -rf "${work:?}"' EXIT

notarize() { # <file>
  [ -n "${NOFORGETTI_NOTARY_KEY:-}" ] || return 0
  local answer; answer="$(xcrun notarytool submit "$1" --key "$NOFORGETTI_NOTARY_KEY" --key-id "$NOFORGETTI_NOTARY_KEY_ID" \
    --issuer "$NOFORGETTI_NOTARY_ISSUER" --wait --timeout 45m --output-format json)"
  echo "$answer"
  case "$answer" in *'"Accepted"'*) ;; *) echo "Apple did not accept $(basename "$1")" >&2; exit 1 ;; esac
}

codesign --verify --deep --strict "$app"
if [ -n "${NOFORGETTI_NOTARY_KEY:-}" ]; then
  ditto -c -k --keepParent "$app" "$work/notary.zip"
  notarize "$work/notary.zip"
  xcrun stapler staple "$app"
fi

# Both replace a file of the same name.
ditto -c -k --keepParent "$app" "$out/$name.zip"

mkdir "$work/image"
ditto "$app" "$work/image/Noforgetti.app"
ln -s /Applications "$work/image/Applications"
hdiutil create -quiet -volname Noforgetti -srcfolder "$work/image" -fs HFS+ -format UDZO -ov "$out/$name.dmg"
if [ -n "${NOFORGETTI_SIGN_IDENTITY:-}" ] && [ "$NOFORGETTI_SIGN_IDENTITY" != - ]; then
  codesign --timestamp --sign "$NOFORGETTI_SIGN_IDENTITY" "$out/$name.dmg"
fi
if [ -n "${NOFORGETTI_NOTARY_KEY:-}" ]; then
  notarize "$out/$name.dmg"
  xcrun stapler staple "$out/$name.dmg"
  spctl --assess --type execute --verbose=2 "$app"
fi
if [ "${NOFORGETTI_OFFLINE_PACKAGE:-}" = 1 ]; then
  # The app packs itself. Parakeet knows the most languages, the small Cohere is the quicker one on a Mac.
  NOFORGETTI_DATA_DIR="$work/data" NOFORGETTI_MODELS_DIR="${NOFORGETTI_MODELS_DIR:-$work/models}" \
    "$app/Contents/MacOS/noforgetti" --offline-package "$work/stick" --model parakeet --model cohere-nano
  packed="$work/stick/Noforgetti offline"
  codesign --verify --deep --strict "$packed/Noforgetti.app"
  ditto -c -k --keepParent --zlibCompressionLevel 1 "$packed" "$out/$name-offline.zip"
fi
ls -l "$out/$name"*
