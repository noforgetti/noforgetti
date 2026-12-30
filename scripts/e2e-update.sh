#!/usr/bin/env bash
# End-to-end test of installing, updating and removing on the Mac, like scripts/e2e-update.ps1 on Windows.
#
#   NOFORGETTI_TEST_SIGN=<command> scripts/e2e-update.sh <Noforgetti.app> [models-folder]
#
# The app is a signed debug build (scripts/mac-bundle.sh --debug): only those take a test folder for the Applications
# folder, a local server for GitHub and a throwaway key for the real one, which is never read. NOFORGETTI_TEST_SIGN is
# the command that signed it, called with <app> <entitlements>, for the new version made here. Steps: the disk image and
# the zip, the app in place and running, a forged update and one with a foreign signature that are refused, a genuine one
# that waits for the end of a recording, replaces the app and starts it again, and removing. Exit code 0 = passed.
set -euo pipefail
source_app="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
root="$(cd "$(dirname "$0")/.." && pwd)"
: "${NOFORGETTI_TEST_SIGN:?names the command that signs an app: <command> <app> <entitlements>}"
# A new folder for every run; the last one stays for a look.
out="$(cd "$(mktemp -d "${TMPDIR:-/tmp}/noforgetti-e2e-update.XXXXXX")" && pwd -P)"
mkdir -p "$out/apps" "$out/data" "$out/new" "$out/foreign"
installed="$out/apps/Noforgetti.app"; exe="$installed/Contents/MacOS/noforgetti"
marker="$installed/Contents/Resources/new"
port=$((18000 + RANDOM % 1000))
export NOFORGETTI_INSTALL_DIR="$out/apps" NOFORGETTI_DATA_DIR="$out/data" NOFORGETTI_MODELS_DIR="${2:-$HOME/Library/Caches/noforgetti-e2e/models}"
export NOFORGETTI_UPDATE_PUBKEY_FILE="$out/good.pub.pem" NOFORGETTI_NO_MICROPHONE=1 NOFORGETTI_UPDATE_OFTEN=1
echo '{"general":{"language":"en","autostart":false},"recording":{"start_mode":"Manual"},"transcription":{"model":"parakeet","separate_speakers":false},"updates":{"auto":false},"onboarding":{"done":true}}' > "$out/data/settings.json"

check() { local what="$1"; shift; if "$@"; then echo "  ok   $what"; else echo "  FAIL $what (see $out)"; exit 1; fi; }
not() { ! "$@"; }
pids() { pgrep -f "^$exe" || true; }
runs() { [ -n "$(pids)" ]; }
is_new() { [ -e "$marker" ]; }
alone() { [ -z "$(find "$out/apps" -mindepth 1 -maxdepth 1 -not -name Noforgetti.app)" ]; }
ended() { ! kill -0 "$old" 2>/dev/null; }
within() { local n="$1"; shift; for _ in $(seq "$n"); do if "$@"; then return 0; fi; sleep 0.2; done; return 1; } # fifths of a second
app() { "$exe" "$@" >> "$out/commands.log" 2>&1; }
cleanup() { for p in $(pids); do kill -9 "$p" 2>/dev/null || true; done; [ -z "${server:-}" ] || kill "$server" 2>/dev/null || true; }
trap cleanup EXIT
start() {
  local given=(); while IFS= read -r line; do given+=(--env "$line"); done < <(env | grep '^NOFORGETTI_')
  open -n -g "${given[@]}" "$installed" --args --tray
}
# Each version is served from a folder of its own.
serve() { mkdir -p "$out/served/$1"; export NOFORGETTI_UPDATE_BASE="http://127.0.0.1:$port/$1"; }
publish() { # <zip> <version> <key>: signs it and writes the manifest, as a release does
  serve "$2"
  NOFORGETTI_UPDATE_KEY_FILE="$out/$3.key.pem" pwsh -NoProfile -File "$root/scripts/build-release.ps1" -SkipBuild -Exe "$1" -Arch mac -Version "$2" \
    -PublicKeyFile "$out/$3.pub.pem" -BaseUrl "$NOFORGETTI_UPDATE_BASE" -OutDir "$out/served/$2" > "$out/publish.log" 2>&1 || { cat "$out/publish.log"; exit 1; }
}

for key in good evil; do
  /usr/bin/openssl ecparam -name prime256v1 -genkey -noout | /usr/bin/openssl pkcs8 -topk8 -nocrypt -out "$out/$key.key.pem"
  /usr/bin/openssl ec -in "$out/$key.key.pem" -pubout -out "$out/$key.pub.pem" 2>/dev/null
done
# The new version: the same app with another file inside, signed by the same hand; and one signed by nobody.
requirement="$(codesign -d -r- "$source_app" 2>&1 | sed -n 's/.*designated => //p')"
for kind in new foreign; do ditto "$source_app" "$out/$kind/Noforgetti.app"; echo new > "$out/$kind/Noforgetti.app/Contents/Resources/new"; done
$NOFORGETTI_TEST_SIGN "$out/new/Noforgetti.app" "$root/crates/desktop/macos/entitlements.plist" >/dev/null 2>&1
codesign --force --sign - "$out/foreign/Noforgetti.app" 2>/dev/null
for kind in new foreign; do ditto -c -k --keepParent "$out/$kind/Noforgetti.app" "$out/$kind.zip"; done
publish "$out/new.zip" 98.0.0 evil
publish "$out/foreign.zip" 98.1.0 good
publish "$out/new.zip" 99.0.0 good
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$out/served" >/dev/null 2>&1 & server=$!
within 25 curl -fs -o /dev/null "http://127.0.0.1:$port/" || true

echo "1. the files people get"
"$root/scripts/mac-package.sh" "$source_app" "$out/packed" 1.0.0 >/dev/null
check "the disk image is whole" hdiutil verify -quiet "$out/packed/Noforgetti-1.0.0-mac.dmg"
ditto -x -k "$out/packed/Noforgetti-1.0.0-mac.zip" "$out/apps"
check "the unpacked app is signed as before" codesign --verify --deep --strict -R="$requirement" "$installed"

echo "1b. opened from the downloads, and nobody wants to move it"
mkdir -p "$out/Downloads"; ditto "$source_app" "$out/Downloads/Noforgetti.app"
NOFORGETTI_OFFER_INSTALL=2 NOFORGETTI_DATA_DIR="$out/tried" "$out/Downloads/Noforgetti.app/Contents/MacOS/noforgetti" 2> "$out/tried.log" & tried=$!
sleep 10
check "it goes on where it is" kill -0 "$tried"
kill "$tried"; wait "$tried" 2>/dev/null || true
check "nothing was moved" codesign --verify --deep --strict -R="$requirement" "$installed"

echo "2. forged updates are refused"
serve 98.0.0; check "signed with another key" not app --update --silent
serve 98.1.0; check "the right key, but an app somebody else signed" not app --update --silent
check "the installed app is as it was" codesign --verify --deep --strict -R="$requirement" "$installed"
check "nothing replaced" not is_new
check "nothing left beside it" alone
check "nothing kept for later" test ! -e "$out/data/update-waiting.zip"

echo "3. a genuine one waits for the end of a recording"
serve 99.0.0
start; check "the app runs" within 50 runs
old="$(pids | head -n 1)"
check "it records" within 50 app --start-recording
sleep 1
check "the update is taken" app --update --silent
check "but not in the middle of the recording" not is_new
check "the app still runs" kill -0 "$old"
app --stop-recording
check "then the new version is in place" within 400 is_new
check "the old one has ended" within 100 ended
check "the new one runs" within 100 runs
check "nothing left beside it" within 50 alone
check "its signature is whole" codesign --verify --deep --strict -R="$requirement" "$installed"

echo "3b. one that waited and cannot be installed is given up"
now="$(pids | head -n 1)"
cp "$out/foreign.zip" "$out/data/waiting.tmp" && mv "$out/data/waiting.tmp" "$out/data/update-waiting.zip"
given_up() { [ ! -e "$out/data/update-waiting.zip" ]; }
check "it is gone" within 100 given_up
check "the app still runs" kill -0 "$now"

echo "4. removing"
within 50 app --show-live || true
check "it says it is done" app --uninstall --remove-data --silent
check "the app has ended" within 50 not runs
check "the app is gone" test ! -e "$installed"
check "the settings are gone" test ! -e "$out/data/settings.json"

echo "PASS: packed, installed, updated, forgeries refused, removed. Output in $out"
