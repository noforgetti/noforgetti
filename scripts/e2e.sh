#!/usr/bin/env bash
# End-to-end test on macOS: a synthetic call from start to note, no human needed. The same checks as scripts/e2e.ps1.
#
# Two macOS voices speak the two sides of a call into WAV files. The app (debug build with GPUI Kit's driver) plays them
# as its "devices" (NOFORGETTI_FAKE_AUDIO), so no microphone, speakers or audio permission is involved. The script clicks
# "Aufnehmen" in the window like a user, types a line into "Deine Notizen", clicks "Stopp", waits for the note and checks
# it. The driver renders the pictures of the window itself; no Screen Recording permission is needed.
#
# A second run kills the app in the middle of a call the way a crash would, a third one right after "Stopp": both calls
# have to come back as notes at the next start. The three do not need each other and run at the same time, each app with
# its own data folder.
#
#   scripts/e2e.sh [models-folder]     exit code 0 = passed; output in $TMPDIR/noforgetti-e2e
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
# A folder of its own: an installed Noforgetti never shares its models with a test build.
models="${1:-$HOME/Library/Caches/noforgetti-e2e/models}"
out="${TMPDIR:-/tmp}/noforgetti-e2e"
rm -rf "${out:?}"; mkdir -p "$out/call"
# German texts, light theme (the labels below are the German ones); short calls count, the test calls are brief;
# past the first start, which has its own view.
# Without the small display: the driver would open it on the screen, as large as the main window.
settings='{"general":{"language":"de","appearance":"Light"},"recording":{"minimum_seconds":5,"show_pill":false},"transcription":{"model":"parakeet"},"onboarding":{"done":true}}'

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

export NOFORGETTI_MODELS_DIR="$models" NOFORGETTI_FAKE_AUDIO="$out/call"
export GPUI_KIT_DRIVER=stdin GPUI_KIT_DRIVER_SIZE=900x640

# Each scene runs in a shell of its own, in "$here"; the single-instance name includes the data folder, so no app hands
# over to another one.
begin() {
  here="$out/$1"; data="$here/data"; pid=""; failed=0
  mkdir -p "$data"; echo "$settings" > "$data/settings.json"
  export NOFORGETTI_DATA_DIR="$data"
  trap '[ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true' EXIT
}
# The app with the driver on its standard input; the script sends one command per line.
start_app() {
  rm -f "$here/commands"; mkfifo "$here/commands"
  "$app" "$@" < "$here/commands" >> "$here/driver.jsonl" 2>> "$here/app.log" &
  pid=$!
  exec 3> "$here/commands"
}
send() { for line in "$@"; do printf '%s\n' "$line" >&3 || true; done; }
kill_app() { kill -9 "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; exec 3>&-; }
quit_app() {
  send quit; exec 3>&-
  for _ in $(seq 60); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
  kill -9 "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true
}
notes() { find "$data/notes" -name '*.md' 2>/dev/null || true; }
unpacked() { find "$data/recordings" -name '*.wav' -not -path '*/import-*' 2>/dev/null || true; }
wait_for() { for _ in $(seq 300); do if "$@"; then return; fi; sleep 1; done; }
written() { [ -n "$(notes)" ]; }
written_and_packed() { [ -n "$(notes)" ] && [ -z "$(unpacked)" ]; }
fail() { echo "FAIL: $1"; failed=1; }

# === 1. a call from the window: record, take notes, stop, read the note
call_from_the_window() {
  begin window
  start_app
  send "wait 3000" 'click label:"Aufnehmen"' "wait 9000"
  sleep 17
  send "screenshot $here/live.png" 'click label:"Deine Notizen"' "type Angebot an die Kanzlei prüfen" "wait 1500" 'find label:"Pause"' 'click label:"Stopp"'
  wait_for written_and_packed
  sleep 3
  send 'find label:"Notiz öffnen"' "screenshot $here/window.png"
  quit_app
  if grep -q '"ok":false' "$here/driver.jsonl"; then fail "a driver command failed: see driver.jsonl"; fi
  note="$(notes | head -n 1)"
  if [ -z "$note" ]; then fail "no note was written"; else
    cp "$note" "$here/note.md"
    # The synthetic voices are not always understood word for word: check words that are, and the typed notes exactly.
    for want in "Guten Morgen" "Euro" "Ich:**" "Meine Notizen" "Angebot an die Kanzlei prüfen" "mic.flac"; do
      grep -qF "$want" "$note" || fail "the note lacks '$want'"
    done
  fi
  [ -n "$(find "$data/recordings" -name '*.flac' 2>/dev/null)" ] || fail "no packed (FLAC) audio was kept"
  [ -z "$(unpacked)" ] || fail "a WAV is left next to the packed audio"
  [ -f "$here/window.png" ] || fail "no picture of the window"
  return "$failed"
}

# === 2. a crash: kill the app mid-call, start again, the call comes back as a note
killed_in_a_call() {
  begin crash
  start_app
  send "wait 3000" 'click label:"Aufnehmen"' "wait 9000"
  sleep 15
  kill_app
  ! written || fail "a note was there before the crash"
  start_app --tray
  wait_for written
  quit_app
  if [ -z "$(notes | tr '\n' '\0' | xargs -0 grep -l 'recovered: true' 2>/dev/null)" ]; then fail "the call that was killed did not come back as a note"; fi
  return "$failed"
}

# === 3. a finished call whose transcription is cut off: the app ends right after "Stopp"
killed_after_the_stop() {
  begin stop
  start_app
  send "wait 3000" 'click label:"Aufnehmen"' "wait 9000"
  sleep 14
  send 'click label:"Stopp"'
  sleep 2
  kill_app
  start_app --tray
  wait_for written
  quit_app
  written || fail "the call cut off after Stopp did not become a note at the next start"
  return "$failed"
}

# The app mends the published model at its first use: once, before three want it at the same moment.
NOFORGETTI_DATA_DIR="$out/first" "$app" --transcribe "$out/call/mic.wav" > "$out/first.log" 2>&1 || { echo "FAIL: the test model does not work: see $out/first.log"; exit 1; }

scenes=()
for scene in call_from_the_window killed_in_a_call killed_after_the_stop; do ( "$scene" ) & scenes+=($!); done
failed=0
for scene in "${scenes[@]}"; do wait "$scene" || failed=1; done

[ "$failed" = 0 ] && echo "PASS: call recorded with notes, transcribed, packed audio, a killed call rescued, and a call cut off after Stopp retried. Output in $out"
exit "$failed"
