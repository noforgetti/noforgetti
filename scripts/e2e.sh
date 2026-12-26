#!/usr/bin/env bash
# End-to-end test on macOS: a synthetic call from start to note, no human needed. The same checks as scripts/e2e.ps1.
#
# Two macOS voices speak the two sides of a call into WAV files. The app (debug build with GPUI Kit's driver) plays them
# as its "devices" (NOFORGETTI_FAKE_AUDIO), so no microphone, speakers or audio permission is involved. The script clicks
# "Aufnehmen" in the window like a user, types a line into "Deine Notizen", clicks "Stopp", waits for the note and checks
# it. The driver renders the pictures of the window itself; no Screen Recording permission is needed.
#
# A second run kills the app in the middle of a call the way a crash would, a third one right after "Stopp": both calls
# have to come back as notes at the next start.
#
#   scripts/e2e.sh [models-folder]     exit code 0 = passed; output in $TMPDIR/noforgetti-e2e
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
# A folder of its own: an installed Noforgetti never shares its models with a test build.
models="${1:-$HOME/Library/Caches/noforgetti-e2e/models}"
out="${TMPDIR:-/tmp}/noforgetti-e2e"
data="$out/data"
rm -rf "$out"; mkdir -p "$out/call" "$data"
# German texts, light theme (the labels below are the German ones); short calls count, the test calls are brief;
# past the first start, which has its own view.
echo '{"general":{"language":"de","appearance":"Light"},"recording":{"minimum_seconds":5},"onboarding":{"done":true}}' > "$data/settings.json"

# --- the speech model, downloaded once from the commit Noforgetti pins; the app mends it when it needs it
parakeet="$models/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8"
if [ ! -f "$parakeet/encoder.int8.onnx" ]; then
  mkdir -p "$parakeet"
  base="https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db"
  for f in encoder.int8.onnx decoder.int8.onnx joiner.int8.onnx tokens.txt; do curl -fsSL --retry 3 -o "$parakeet/$f" "$base/$f"; done
fi

# --- a synthetic call: "me" on the microphone, "the others" on the speakers (German voices)
speak() { say -v "$2" -o "$out/call/$1.wav" --file-format=WAVE --data-format=LEI16@16000 "$3"; }
speak mic Anna "Guten Morgen zusammen. Wir besprechen heute das Angebot für die Kanzlei Müller."
others="Danke. Der Preis liegt bei neunundfünfzig Euro pro Person und Jahr."
speak system Markus "$others" 2>/dev/null || speak system Anna "$others"

# --- build with the driver
(cd "$root" && cargo build -p noforgetti --features driver)
app="${CARGO_TARGET_DIR:-$root/target}/debug/noforgetti"

# The single-instance name includes the data folder, so this run never hands over to another app.
export NOFORGETTI_DATA_DIR="$data" NOFORGETTI_MODELS_DIR="$models" NOFORGETTI_FAKE_AUDIO="$out/call"
export GPUI_KIT_DRIVER=stdin GPUI_KIT_DRIVER_SIZE=900x640

# The app with the driver on its standard input; the script sends one command per line.
pid=""
start_app() {
  rm -f "$out/commands"; mkfifo "$out/commands"
  "$app" "$@" < "$out/commands" >> "$out/driver.jsonl" 2>> "$out/app.log" &
  pid=$!
  exec 3> "$out/commands"
}
send() { for line in "$@"; do printf '%s\n' "$line" >&3 || true; done; }
kill_app() { kill -9 "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; exec 3>&-; }
quit_app() {
  send quit; exec 3>&-
  for _ in $(seq 60); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
  kill -9 "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true
}
trap '[ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true' EXIT
notes() { find "$data/notes" -name '*.md' 2>/dev/null || true; }
count() { notes | wc -l | tr -d ' '; }
unpacked() { find "$data/recordings" -name '*.wav' -not -path '*/import-*' 2>/dev/null || true; }
wait_for() { for _ in $(seq 100); do if "$@"; then return; fi; sleep 3; done; }
more_than() { [ "$(count)" -gt "$1" ]; }
written_and_packed() { [ -n "$(notes)" ] && [ -z "$(unpacked)" ]; }
failed=0
fail() { echo "FAIL: $1"; failed=1; }

# === 1. a call from the window: record, take notes, stop, read the note
start_app
send "wait 3000" 'click label:"Aufnehmen"' "wait 9000"
sleep 17
send "screenshot $out/live.png" 'click label:"Deine Notizen"' "type Angebot an die Kanzlei prüfen" "wait 1500" 'find label:"Pause"' 'click label:"Stopp"'
wait_for written_and_packed
sleep 3
send 'find label:"Notiz öffnen"' "screenshot $out/window.png"
quit_app
if grep -q '"ok":false' "$out/driver.jsonl"; then fail "a driver command failed: see driver.jsonl"; fi
note="$(notes | head -n 1)"
if [ -z "$note" ]; then fail "no note was written"; else
  cp "$note" "$out/note.md"
  # The synthetic voices are not always understood word for word: check words that are, and the typed notes exactly.
  for want in "Guten Morgen" "Euro" "Ich:**" "Meine Notizen" "Angebot an die Kanzlei prüfen" "mic.flac"; do
    grep -qF "$want" "$note" || fail "the note lacks '$want'"
  done
fi
[ -n "$(find "$data/recordings" -name '*.flac' 2>/dev/null)" ] || fail "no packed (FLAC) audio was kept"
[ -z "$(unpacked)" ] || fail "a WAV is left next to the packed audio"
[ -f "$out/window.png" ] || fail "no picture of the window"

# === 2. a crash: kill the app mid-call, start again, the call comes back as a note
before="$(count)"
start_app
send "wait 3000" 'click label:"Aufnehmen"' "wait 9000"
sleep 15
kill_app
start_app --tray
wait_for more_than "$before"
quit_app
if [ -z "$(notes | tr '\n' '\0' | xargs -0 grep -l 'recovered: true' 2>/dev/null)" ]; then fail "the call that was killed did not come back as a note"; fi

# === 3. a finished call whose transcription is cut off: the app ends right after "Stopp"
before="$(count)"
start_app
send "wait 3000" 'click label:"Aufnehmen"' "wait 9000"
sleep 14
send 'click label:"Stopp"'
sleep 2
kill_app
start_app --tray
wait_for more_than "$before"
quit_app
if ! more_than "$before"; then fail "the call cut off after Stopp did not become a note at the next start"; fi

[ "$failed" = 0 ] && echo "PASS: call recorded with notes, transcribed, packed audio, a killed call rescued, and a call cut off after Stopp retried. Output in $out"
exit "$failed"
