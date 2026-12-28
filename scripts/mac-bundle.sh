#!/usr/bin/env bash
# Builds Noforgetti.app: the program, its Info.plist with the version from Cargo.toml, icon, German and English texts for
# the questions macOS asks, the login item, and a signature over all of it.
#
#   scripts/mac-bundle.sh [--debug] [--driver] [--no-build] [--out <folder>]
#
# --debug     a debug build (default: release)
# --driver    with GPUI Kit's driver, for test scripts (debug builds)
# --no-build  take the program that is already built
# --out       where Noforgetti.app goes (default: target/mac, a debug build target/mac-debug)
#
# Signed with $NOFORGETTI_SIGN_IDENTITY, a "Developer ID Application" identity for a release. Without it the signature is
# ad hoc: the app runs, but macOS forgets the permissions with every new build.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
target="${CARGO_TARGET_DIR:-$root/target}"
profile=release build=1 out= features=()
while [ $# -gt 0 ]; do
  case "$1" in
    --debug) profile=debug ;;
    --driver) features=(--features driver) ;;
    --no-build) build=0 ;;
    --out) out="$2"; shift ;;
    *) echo "unknown: $1" >&2; exit 2 ;;
  esac
  shift
done
# Never in each other's place: nobody can tell by looking at it that an app is a debug build.
[ -n "$out" ] || { [ "$profile" = debug ] && out="$target/mac-debug" || out="$target/mac"; }

parts="$root/crates/desktop/macos"
if [ "$build" = 1 ]; then
  flags=(); [ "$profile" = debug ] || flags=(--release)
  (cd "$root" && cargo build -p noforgetti --locked ${flags[@]+"${flags[@]}"} ${features[@]+"${features[@]}"})
fi

app="$out/Noforgetti.app"
rm -rf "${app:?}"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Library/LaunchAgents"
cp "$target/$profile/noforgetti" "$app/Contents/MacOS/noforgetti"
cp "$parts/Info.plist" "$app/Contents/Info.plist"
cp "$parts/Noforgetti.icns" "$app/Contents/Resources/"
cp -R "$parts/en.lproj" "$parts/de.lproj" "$app/Contents/Resources/"
cp "$parts/login.plist" "$app/Contents/Library/LaunchAgents/com.noforgetti.desktop.login.plist"

# macOS wants numbers and dots only: 1.2.0-beta.1 is 1.2.0 there; the app itself shows the whole version.
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)"
for key in CFBundleShortVersionString CFBundleVersion; do
  /usr/bin/plutil -replace "$key" -string "${version%%-*}" "$app/Contents/Info.plist"
done

identity="${NOFORGETTI_SIGN_IDENTITY:--}"
stamp=--timestamp; [ "$identity" != - ] || stamp=--timestamp=none
codesign --force --options runtime "$stamp" --entitlements "$parts/entitlements.plist" --sign "$identity" "$app"
codesign --verify --strict "$app"
echo "$app"
