#!/usr/bin/env bash
# The part of a recording that scripts/e2e.sh leaves out: what the Mac really plays, heard by the signed app.
#
#   scripts/e2e-system-audio.sh <Noforgetti.app> [models-folder]
#
# The app needs a signature that stays the same between builds (scripts/mac-bundle.sh with NOFORGETTI_SIGN_IDENTITY) and
# the permissions for microphone and system audio, given once by a person. It is started through `open`: started from a
# terminal, macOS would ask on behalf of the terminal, and without the permission deliver silence and no error.
#
# The microphone stays off, so nobody in the room is recorded. A voice reads a sentence aloud while the app records, the volume is as it is. The sentence has to be in the note, on the
# side of the others. Exit code 0 = passed.
set -euo pipefail
app="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
models="${2:-$HOME/Library/Caches/noforgetti-e2e/models}"
exe="$app/Contents/MacOS/noforgetti"
out="${TMPDIR:-/tmp}/noforgetti-e2e-audio"
rm -rf "${out:?}"; mkdir -p "$out/data"
export NOFORGETTI_DATA_DIR="$out/data"
echo '{"general":{"language":"de"},"recording":{"minimum_seconds":5,"start_mode":"Manual"},"onboarding":{"done":true}}' > "$out/data/settings.json"

open -n -g --env NOFORGETTI_DATA_DIR="$NOFORGETTI_DATA_DIR" --env NOFORGETTI_MODELS_DIR="$models" --env NOFORGETTI_NO_MICROPHONE=1 --stderr "$out/app.log" "$app" --args --tray
pid=""
for _ in $(seq 50); do pid="$(pgrep -nf "^$exe" || true)"; [ -z "$pid" ] || break; sleep 0.2; done
[ -n "$pid" ] || { echo "FAIL: the app did not start"; exit 1; }
trap 'kill "$pid" 2>/dev/null || true' EXIT
for _ in $(seq 50); do "$exe" --start-recording 2>/dev/null && break; sleep 0.2; done
sleep 2
say -v Anna "Guten Morgen zusammen. Der Preis liegt bei neunundfünfzig Euro pro Person und Jahr."
sleep 1
"$exe" --stop-recording
note=""
for _ in $(seq 120); do note="$({ find "$out/data/notes" -name "*.md" 2>/dev/null || true; } | head -n 1)"; [ -z "$note" ] || break; sleep 0.5; done
grep -h "audio\|tap\|permission" "$out/data/logs/"*.log 2>/dev/null | tail -n 12 || true
[ -n "$note" ] || { echo "FAIL: no note, see $out"; exit 1; }
sed -n '/^## /,$p' "$note"
failed=0
for want in "Teilnehmer" "Euro"; do grep -q "$want" "$note" || { echo "FAIL: the note lacks '$want'"; failed=1; }; done
[ "$failed" = 0 ] && echo "PASS: what the Mac played is in the note"
exit "$failed"
