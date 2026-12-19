#!/usr/bin/env bash
# End-to-end test of the rebuild on macOS: a synthetic call from start to note, no human needed.
#
# Two macOS voices speak the two sides of a call into WAV files. The app (debug build with GPUI
# Kit's driver) plays them as its "devices" (NOFORGETTI_FAKE_AUDIO), so no microphone, speakers or
# audio permission is involved. The script clicks "Aufnahme starten" and "Aufnahme beenden" like a
# user, waits for the transcription, checks the status line and the note, and saves a screenshot
# of the window (the driver renders it offscreen; no Screen Recording permission needed).
#
#   scripts/e2e.sh [models-folder]     exit code 0 = passed; output in $TMPDIR/noforgetti-e2e
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
models="${1:-$HOME/Library/Application Support/Noforgetti/models}"
out="${TMPDIR:-/tmp}/noforgetti-e2e"
rm -rf "$out"; mkdir -p "$out/call" "$out/data"

# --- the speech model and VAD, downloaded once from the commits Noforgetti pins
parakeet="$models/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8"
if [ ! -f "$parakeet/encoder.int8.onnx" ]; then
  mkdir -p "$parakeet"
  base="https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db"
  for f in encoder.int8.onnx decoder.int8.onnx joiner.int8.onnx tokens.txt; do curl -fL --retry 3 -o "$parakeet/$f" "$base/$f"; done
fi
[ -f "$models/silero_vad.onnx" ] || curl -fL --retry 3 -o "$models/silero_vad.onnx" \
  "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx"

# --- a synthetic call: "me" on the microphone, "the others" on the speakers (German voices)
say -v Anna -o "$out/call/mic.wav" --file-format=WAVE --data-format=LEI16@16000 \
  "Guten Morgen zusammen. Wir besprechen heute das Angebot für die Kanzlei Müller."
say -v Markus -o "$out/call/system.wav" --file-format=WAVE --data-format=LEI16@16000 \
  "Danke. Der Preis liegt bei neunundfünfzig Euro pro Person und Jahr." 2>/dev/null \
  || say -v Anna -o "$out/call/system.wav" --file-format=WAVE --data-format=LEI16@16000 \
  "Danke. Der Preis liegt bei neunundfünfzig Euro pro Person und Jahr."

# --- build with the driver and run it like a user would
(cd "$root" && cargo build -p noforgetti --features driver)
# Past the first start, which has its own window.
echo '{"onboarding":{"done":true}}' > "$out/data/settings.json"
printf '%s\n' \
  "wait 3000" \
  'click label:"Aufnahme starten"' \
  "wait 9000" \
  'click label:"Aufnahme beenden"' \
  "wait 40000" \
  "find role:status" \
  "screenshot $out/window.png" \
  "quit" |
  NOFORGETTI_DATA_DIR="$out/data" NOFORGETTI_MODELS_DIR="$models" NOFORGETTI_FAKE_AUDIO="$out/call" \
  GPUI_KIT_DRIVER=stdin GPUI_KIT_DRIVER_SIZE=900x640 \
  "$root/target/debug/noforgetti" | grep '^{' > "$out/driver.jsonl" || true

# --- checks
failed=0
fail() { echo "FAIL: $1"; failed=1; }
grep -q '"ok":false' "$out/driver.jsonl" && fail "a driver command failed: see driver.jsonl"
grep -q 'Fertig' "$out/driver.jsonl" || fail "the status never said Fertig"
note="$(find "$out/data" -name note.md | head -n 1)"
if [ -z "$note" ]; then fail "no note was written"; else
  cp "$note" "$out/note.md"
  for want in "Kanzlei Müller" "59 Euro" "**Ich**" "**Andere**"; do grep -qF "$want" "$note" || fail "the note lacks '$want'"; done
fi
[ -f "$out/window.png" ] || fail "no screenshot"
[ "$failed" = 0 ] && echo "PASS: call recorded, transcribed and shown. Output in $out"
exit "$failed"
