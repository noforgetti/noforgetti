# Makes the same spoken sample in every audio and video format people bring, plus broken and odd
# files, then runs the format tests against them. Needs ffmpeg on PATH.
#   .\scripts\audio-formats.ps1            # fixtures into %TEMP%\noforgetti-formats, then cargo test
param([string]$Out = (Join-Path $env:TEMP "noforgetti-formats"), [switch]$NoTest)
$ErrorActionPreference = "Stop"
if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) { throw "ffmpeg is not on PATH." }

Remove-Item $Out -Recurse -Force -ErrorAction SilentlyContinue
$broken = Join-Path $Out "broken"; $edge = Join-Path $Out "edge"
New-Item -ItemType Directory $Out, $broken, $edge | Out-Null

# The spoken sample, from the voice of the system; any voice will do.
$text = "Guten Tag, hier spricht die Kanzlei Müller. Wir besprechen heute das Angebot über neunundfünfzig Euro und den Termin am Dienstag."
if ($IsMacOS) {
  & say -o (Join-Path $Out "speech.src") --file-format=WAVE --data-format=LEI16@22050 $text
} else {
  Add-Type -AssemblyName System.Speech
  $voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
  $voice.SetOutputToWaveFile((Join-Path $Out "speech.src"))
  $voice.Speak($text)
  $voice.Dispose()
}
$src = Join-Path $Out "speech.src"
function ff { & ffmpeg -v error -y @args; if ($LASTEXITCODE) { throw "ffmpeg $args" } }

# One file per format; all must decode to the full length with sound.
$formats = @{
  "mp3" = "-c:a libmp3lame -b:a 64k"; "m4a" = "-c:a aac"; "aac" = "-c:a aac"; "m4b" = "-c:a aac -f mp4"
  "flac" = "-c:a flac"; "ogg" = "-c:a libvorbis"; "opus" = "-c:a libopus"; "oga" = "-c:a libopus -f ogg"
  "webm" = "-c:a libopus"; "wma" = "-c:a wmav2"; "aiff" = ""; "3gp" = "-c:a aac"; "mka" = "-c:a libopus"
  "wav" = "-c:a pcm_s24le -ar 48000 -ac 2"
}
$encoders = (& ffmpeg -v error -encoders) -join "`n"
if ($encoders -notmatch 'libvorbis') { $formats['ogg'] = '-c:a vorbis -strict experimental -ac 2' }
# Windows' own formats are read by Windows.
$windowsOnly = if ($IsMacOS) { 'wma', 'wmv', 'avi' } else { @() }
foreach ($ext in $formats.Keys | Where-Object { $_ -notin $windowsOnly }) { ff -i $src @($formats[$ext] -split " " | Where-Object { $_ }) (Join-Path $Out "speech.$ext") }
if ($encoders -match "libopencore_amrnb") { ff -i $src -ar 8000 "-c:a" libopencore_amrnb (Join-Path $Out "speech.amr") } else { "This ffmpeg writes no AMR: left out." }
ff -i $src "-c:a" alac (Join-Path $Out "speech-alac.m4a")
ff -i $src "-c:a" pcm_u8 -ar 11025 (Join-Path $Out "speech-8bit.wav")
ff -i $src "-c:a" pcm_f32le -ar 96000 (Join-Path $Out "speech-float96k.wav")
$seconds = (& ffprobe -v error -show_entries format=duration -of csv=p=0 (Join-Path $Out "speech.flac")).Trim()
foreach ($video in @("mp4|-c:v libx264 -c:a aac", "mov|-c:v libx264 -c:a aac", "mkv|-c:v libx264 -c:a libopus", "avi|-c:v mpeg4 -c:a libmp3lame", "wmv|-c:v wmv2 -c:a wmav2")) {
  $ext, $codecs = $video -split "\|"
  if ($ext -in $windowsOnly) { continue }
  ff -f lavfi -i "color=c=black:s=320x240:d=$seconds" -i $src -shortest @($codecs -split " ") (Join-Path $Out "speech-video.$ext")
}
Set-Content (Join-Path $Out "seconds.txt") $seconds

# Odd but valid: each name ends in __<seconds>; "silence" ones carry no sound.
ff -i $src "-c:a" libopus -f ogg (Join-Path $edge "opus-named-mp3__$seconds.mp3")
ff -i $src "-c:a" libmp3lame -f mp3 (Join-Path $edge "mp3-named-ogg__$seconds.ogg")
ff -f lavfi -i "sine=frequency=440:duration=12" -filter_complex "[0]pan=5.1|c0=c0|c1=c0|c2=c0|c3=c0|c4=c0|c5=c0" "-c:a" aac (Join-Path $edge "surround51__12.m4a")
ff -f lavfi -i "anullsrc=r=44100:cl=stereo" -t 10 (Join-Path $edge "silence__10.wav")
ff -f lavfi -i "anullsrc=r=16000:cl=mono" -t 7200 "-c:a" libmp3lame "-b:a" 32k (Join-Path $edge "silence-two-hours__7200.mp3")
ff -f lavfi -i "sine=frequency=300:duration=1" "-c:a" libopus (Join-Path $edge "one-second__1.opus")

# Broken: each must fail cleanly and fast, never hang or crash.
[IO.File]::WriteAllBytes((Join-Path $broken "empty.wav"), [byte[]]@())
$random = New-Object byte[] 200000; (New-Object Random 7).NextBytes($random)
[IO.File]::WriteAllBytes((Join-Path $broken "random.mp3"), $random)
[IO.File]::WriteAllBytes((Join-Path $broken "random.opus"), [byte[]](@(0x4F, 0x67, 0x67, 0x53) + $random[0..9999]))
[IO.File]::WriteAllText((Join-Path $broken "text.m4a"), "not audio")
ff -f lavfi -i "color=c=black:s=320x240:d=3" "-c:v" libx264 -an (Join-Path $broken "video-without-sound.mp4")
$m4a = [IO.File]::ReadAllBytes((Join-Path $Out "speech.m4a"))
[IO.File]::WriteAllBytes((Join-Path $broken "cut-off.m4a"), $m4a[0..([int]($m4a.Length / 3))])

Remove-Item $src
Write-Host "Fixtures in $Out"
if ($NoTest) { return }
$env:NOFORGETTI_FORMAT_FIXTURES = $Out
Set-Location (Join-Path $PSScriptRoot "..")
cargo test -p noforgetti-core --release --test audio_formats -- --nocapture
