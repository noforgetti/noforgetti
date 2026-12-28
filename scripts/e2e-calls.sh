#!/usr/bin/env bash
# End-to-end test of noticing calls on the Mac, with real ones:
#
#   scripts/e2e-calls.sh <Noforgetti.app> [models-folder]
#
# - in every Chromium browser that is installed: a page that calls itself (WebRTC, two ends in one page), in a browser
#   profile of its own that is gone afterwards;
# - in an app that takes itself for Zoom: a small program made here, with a microphone and a playback.
#
# Each is a dictation first, which must not be recorded, then a call, then muted for a while, then hung up. The app has to
# start by itself, go on while muted, end by itself and write a note. The microphone is really opened by the caller, or
# there is nothing to notice, but Noforgetti does not record it (NOFORGETTI_NO_MICROPHONE), and what is played is quiet.
# A debug build (scripts/mac-bundle.sh --debug), signed. Exit code 0 = passed.
set -euo pipefail
app="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; exe="$app/Contents/MacOS/noforgetti"
models="${2:-$HOME/Library/Caches/noforgetti-e2e/models}"
out="$(cd "$(mktemp -d "${TMPDIR:-/tmp}/noforgetti-e2e-calls.XXXXXX")" && pwd -P)"
port=$((19000 + RANDOM % 1000))
started=()
trap cleanup EXIT
failed=0
within() { local n="$1"; shift; for _ in $(seq "$n"); do if "$@"; then return 0; fi; sleep 0.5; done; return 1; } # half seconds
check() { local what="$1"; shift; if "$@"; then echo "  ok   $what"; else echo "  FAIL $what (see $data)"; failed=1; return 1; fi; }
not() { ! "$@"; }

say -v Anna -o "$out/speech.wav" --file-format=WAVE --data-format=LEI16@24000 \
  "Guten Morgen zusammen. Der Preis liegt bei neunundfünfzig Euro pro Person und Jahr. Wir sehen uns am Dienstag um zehn Uhr wieder."

# ---- the page
mkdir -p "$out/www"; cp "$out/speech.wav" "$out/www/"
cat > "$out/www/index.html" <<'HTML'
<!doctype html><title>Test call</title><script>
const state = new URLSearchParams(location.search).get("state");
let mic, ends = [], context, now = "";
async function microphone(on) {
  if (on && !mic) mic = await navigator.mediaDevices.getUserMedia({ audio: true });
  if (!on && mic) { mic.getTracks().forEach((t) => t.stop()); mic = null; }
}
async function call() {
  context = new AudioContext();
  const sound = await context.decodeAudioData(await (await fetch("speech.wav")).arrayBuffer());
  const source = context.createBufferSource(), line = context.createMediaStreamDestination();
  source.buffer = sound; source.loop = true; source.connect(line); source.start();
  const a = new RTCPeerConnection(), b = new RTCPeerConnection();
  a.onicecandidate = (e) => b.addIceCandidate(e.candidate); b.onicecandidate = (e) => a.addIceCandidate(e.candidate);
  b.ontrack = (e) => { const el = new Audio(); el.srcObject = e.streams[0]; el.volume = 0.02; el.play(); ends.push(el); };
  line.stream.getTracks().forEach((t) => a.addTrack(t, line.stream));
  await a.setLocalDescription(await a.createOffer()); await b.setRemoteDescription(a.localDescription);
  await b.setLocalDescription(await b.createAnswer()); await a.setRemoteDescription(b.localDescription);
  ends.push(a, b);
}
function hangUp() { ends.forEach((e) => (e.close ? e.close() : e.pause())); ends = []; context?.close(); context = null; }
async function follow() {
  const want = (await (await fetch(state, { cache: "no-store" })).text()).trim();
  if (want === now) return;
  now = want; document.title = "Test " + want;
  if (want === "dictation") await microphone(true);
  if (want === "call") { await microphone(true); if (!ends.length) await call(); }
  if (want === "muted") await microphone(false);
  if (want === "over") { hangUp(); await microphone(false); }
}
setInterval(() => follow().catch((e) => (document.title = "failed " + e)), 500);
</script>
HTML
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$out/www" >/dev/null 2>&1 & started+=($!)

# ---- the app that takes itself for Zoom
zoom="$out/zoom.us.app"; mkdir -p "$zoom/Contents/MacOS"
cat > "$zoom/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>us.zoom.noforgettitest</string>
<key>CFBundleExecutable</key><string>call</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Test</string></dict></plist>
PLIST
cat > "$out/call.m" <<'OBJC'
#import <AVFoundation/AVFoundation.h>
// call <state file> <sound>: holds the microphone and plays, as the state file says.
int main(int argc, const char **argv) { @autoreleasepool {
  NSString *file = @(argv[1]); AVAudioEngine *mic = nil;
  AVAudioPlayer *others = [[AVAudioPlayer alloc] initWithContentsOfURL:[NSURL fileURLWithPath:@(argv[2])] error:nil];
  others.volume = 0.02; others.numberOfLoops = -1;
  for (;;) { @autoreleasepool {
    NSString *want = [[NSString stringWithContentsOfFile:file encoding:NSUTF8StringEncoding error:nil] stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    BOOL listens = [want isEqual:@"call"] || [want isEqual:@"dictation"], talks = [want isEqual:@"call"] || [want isEqual:@"muted"];
    if (listens && !mic) { mic = [AVAudioEngine new]; [mic.inputNode installTapOnBus:0 bufferSize:4096 format:nil block:^(AVAudioPCMBuffer *b, AVAudioTime *t) {}]; [mic startAndReturnError:nil]; }
    if (!listens && mic) { [mic stop]; mic = nil; }
    if (talks != others.playing) { if (talks) [others play]; else [others pause]; }
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.3]];
  } }
} }
OBJC
clang -fobjc-arc -framework Foundation -framework AVFoundation "$out/call.m" -o "$zoom/Contents/MacOS/call"
codesign --force --sign - "$zoom" 2>/dev/null

records() { find "$data/recordings" -name system.wav 2>/dev/null | grep -q .; }
note() { find "$data/notes" -name '*.md' 2>/dev/null | head -n 1; }
written() { [ -n "$(note)" ]; }
now() { echo "$1" > "$state"; }

scene() { # <name> <what the note says it was> <does a dictation count as one?> <what is not to be noticed> [NAME=value …]
  local name="$1" app_name="$2" dictation="$3" others="$4" before pid; shift 4
  echo "$name"
  data="$out/data-$name"; mkdir -p "$data"
  echo '{"general":{"language":"de","autostart":false},"recording":{"disabled_apps":["'"$others"'"],"start_mode":"Always","minimum_seconds":5,"show_pill":false},"transcription":{"model":"cohere-nano","separate_speakers":false},"updates":{"auto":false},"onboarding":{"done":true}}' > "$data/settings.json"
  local given=(); for v in "$@"; do given+=(--env "$v"); done
  # Only the app of this scene is ended afterwards: the one that was not there before.
  mkdir "$out/opening" 2>/dev/null || within 40 mkdir "$out/opening" 2>/dev/null
  before="$(pgrep -f "^$exe" || true)"
  open -n -g --env NOFORGETTI_DATA_DIR="$data" --env NOFORGETTI_MODELS_DIR="$models" --env NOFORGETTI_NO_MICROPHONE=1 ${given[@]+"${given[@]}"} "$app" --args --tray
  sleep 4; pid="$(pgrep -f "^$exe" | grep -vxF "${before:-none}" | head -n 1)"; rmdir "$out/opening"; echo "$pid" >> "$out/pids"
  if [ "$dictation" = no ]; then now dictation; sleep 12; check "a dictation is left alone" not records || true; fi
  now call
  check "the call is noticed and recorded" within 40 records || { kill "$pid"; return 1; }
  sleep 8; now muted; sleep 25
  check "it goes on while the user is muted" not written || true
  now call; sleep 4; now over
  check "it ends by itself, and the note is there" within 160 written || { kill "$pid"; return 1; }
  check "the note says it was $app_name" grep -q "$app_name" "$(note)" || true
  kill "$pid"
  return "$failed"
}

# Two calls at the same time: each app looks for its own kind only.
zoom_call() {
  state="$out/zoom.txt"; now waiting
  "$zoom/Contents/MacOS/call" "$state" "$out/speech.wav" & local caller=$!
  scene Zoom Zoom yes Browser NOFORGETTI_HEAR_ONLY=$caller || failed=1
  kill $caller; return "$failed"
}
browser_calls() {
  mkdir -p "$out/heard"; cp "$out/speech.wav" "$out/heard/system.wav"
  local any=0 result=0 browser name
  for browser in "Google Chrome" "Google Chrome Beta" "Microsoft Edge" "Brave Browser"; do
    [ -d "/Applications/$browser.app" ] || continue
    any=1; failed=0; name="${browser// /-}"; state="$out/www/$name.txt"; now waiting
    # In a profile of its own: nothing of the user's browser is touched. The page may use the microphone without asking.
    "/Applications/$browser.app/Contents/MacOS/$browser" --user-data-dir="$out/profile-$name" --no-first-run --no-default-browser-check \
      --use-fake-ui-for-media-stream --autoplay-policy=no-user-gesture-required --window-size=420,300 \
      --app="http://127.0.0.1:$port/?state=$name.txt" >/dev/null 2>&1 &
    local browser_pid=$!
    sleep 4
    scene "$name" Browser no Zoom NOFORGETTI_FAKE_AUDIO="$out/heard" || result=1
    kill $browser_pid 2>/dev/null || true
  done
  [ "$any" = 1 ] || echo "no Chromium browser is installed: that part is left out"
  return "$result"
}
cleanup() {
  for p in ${started[@]+"${started[@]}"} $(cat "$out/pids" 2>/dev/null); do kill "$p" 2>/dev/null || true; done
  pkill -f "$out/" 2>/dev/null || true
}
( zoom_call ) > "$out/zoom.log" 2>&1 & a=$!
( browser_calls ) & b=$!
all=0; wait $b || all=1; wait $a || all=1
cat "$out/zoom.log"
[ "$all" = 0 ] && echo "PASS: calls noticed, followed while muted, ended by themselves. Output in $out"
exit "$all"
