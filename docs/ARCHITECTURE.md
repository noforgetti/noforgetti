# Architecture

How Noforgetti is put together, and why some parts look the way they do. Read this before changing detection, recording or transcription. The user-facing behaviour is described in the [README](../README.md).

## Principles

- **Local only.** No service of our own, no telemetry. Network access is limited to model downloads, the update manifest and, only when the user turns summaries on, the chosen summary provider (an Ollama server, by default on the same PC, OpenAI through the user's ChatGPT plan, or an API-key provider: Anthropic, OpenRouter, OpenAI, Google Gemini, Mistral, Groq, DeepSeek, xAI or an own OpenAI-compatible server) and, only when the user clicks *Send* for feedback or an error report, Sentry in the EU. Audio never leaves the PC; speech recognition always runs locally. The main window's web UI is served from the exe, never from the internet.
- **One self-contained exe.** .NET runtime, NAudio, Whisper.net (CPU and Vulkan) and sherpa-onnx native libraries are bundled into `Noforgetti.exe` and unpacked to a cache under `%TEMP%` on first start. The built web UI is an embedded resource; only the WebView2 runtime comes from Windows.
- **A platform-neutral core.** Settings, pipeline, transcription, notes, history, summaries and the UI bridge live in `Noforgetti.Core` (`net10.0`, no OS APIs). Whatever needs the operating system sits behind small interfaces, so macOS and Linux hosts can later reuse the same core and web UI. Only the Windows host exists today.
- **Per user, no admin.** Install folder, registry entries and data all live in the user profile.
- **Never lose a meeting.** Every design trade-off around recording favours keeping audio over keeping the code simple.
- **Config is the extension point.** Behaviour that someone might reasonably want different is an `AppConfig` property with a default.

## Components

```
src/Noforgetti.Core/         net10.0, no OS APIs
  Configuration/              AppConfig (settings model), SummaryConfig, ConfigStore (JSON load/save, vault guess)
  Pipeline/                   MeetingPipeline (record -> transcribe -> write, segments, discard), AppState
  Platform/                   IAudioPlatform, IMeetingRecorder: what the OS must provide for audio
  Recording/                  RecordingResult, RecordingFiles
  Transcription/              ITranscriber, SpeechModel (catalog), SherpaTranscriber, WhisperTranscriber,
                              PcmWav (reads our own WAVs), EchoFilter, ModelStorage
  Notes/                      NoteWriter (Markdown + frontmatter), AfterNoteHook
  History/                    MeetingIndex (history list parsed from the notes)
  Summaries/                  SummaryService (writes the summary section), OllamaSummarizer, ClaudeSummarizer,
                              ApiSummarizer (OpenAI-compatible providers), ChatGptSummarizer, ChatGptAccount
  Ui/                         UiBridge (state, settings and actions of the web UI as JSON), IHostServices
  Infrastructure/             L (localisation), Log, Paths, FileNames, SecretStore (+ ISecretProtector)
src/Noforgetti/              Windows host (WinForms, net10.0-windows)
  Program.cs                  Entry point: CLI dispatch, install offer, single-instance mutex
  TrayApplicationContext.cs   Tray icon, short menu, call card and notices; owns CallMonitor, MeetingPipeline, UpdateService
  Detection/                  AudioSessionProbe, MicrophoneConsentProbe, CallMonitor, MeetingTitleResolver
  Recording/                  MeetingRecorder (two WASAPI tracks), TrackWriter, DeviceLocator, AudioCompressor
  Transcription/              AudioConverter (any audio file -> 16 kHz mono)
  Platform/                   WindowsAudioPlatform, WindowsHost (IHostServices), WindowsSecretProtector (DPAPI)
  History/                    AudioPlayer (classic window only: mixes both tracks)
  UI/                         AppWindow (WebView2 main window), CallCard, NoticeCard, CornerPopup, MenuRenderer,
                              NoteWindow; classic MainWindow and HistoryPage (fallback without WebView2);
                              SetupWindows (setup wizard, uninstall dialog), Theme, Controls
  App/, Editor/               Built web bundles, embedded as resources (generated, do not edit)
  Diagnostics/                SelfTest: --selftest, --transcribe, --summarize, --screenshot, --open-window, --version, --help
  Infrastructure/             Installer, UpdateService, RemoteControl, StartupRegistration, TrayIcons, LegacyMigration
web/app/                      Main window: Preact, esbuild, plain CSS; `npm run build` writes src/Noforgetti/App
web/editor/                   Note module (markdown-it, CodeMirror) used by the main window; its own build writes
                              src/Noforgetti/Editor for NoteWindow
tests/Noforgetti.Tests/      xUnit tests; InternalsVisibleTo gives them the internal types
```

## Data flow

```mermaid
sequenceDiagram
    participant W as Windows audio and privacy
    participant M as CallMonitor
    participant P as MeetingPipeline
    participant R as MeetingRecorder
    participant Q as Transcription worker
    participant N as NoteWriter
    loop every 2 s
        M->>W: meeting app capture session active, mic marked in use by it, or a browser with a meeting window
    end
    M->>P: CallStarted after 2 hits (tray checks start mode and remembered titles, shows the card)
    P->>R: Start with resolved meeting title
    R->>R: write system and mic WAV, flush headers every 5 s
    M->>P: CallEnded after 6 misses
    P->>R: Stop
    P->>Q: queue RecordingResult
    Q->>Q: convert to 16 kHz mono, transcribe each track
    Q->>Q: EchoFilter, compress if keep audio
    Q->>N: write or append note
    N-->>P: note path, then optional summary and after-note hook
```

1. **Detection** (`Detection/`). `CallMonitor` polls the probes every `PollSeconds` and debounces: `StartAfterConsecutiveHits` positive polls raise `CallStarted`, `StopAfterConsecutiveMisses` negative polls raise `CallEnded`. It records the `CallSource` (process name, browser or not) for the title. Manual start/stop and remote control call `OverrideState` so the monitor's view stays consistent.
2. **Start decision** (`TrayApplicationContext.OnCallStarted`). A title on `NeverRecordTitles` is ignored; `StartMode = Manual` waits for the user unless the title is on `AlwaysRecordTitles`; everything else starts recording at once. In `Ask` mode a `CallCard` then asks to keep or discard; *Don't record* calls `MeetingPipeline.DiscardRecording`, which deletes the files and marks the meeting start so queued segments of it are deleted instead of transcribed.
3. **Recording** (`Recording/MeetingRecorder`). Two independent WAV files per meeting: WASAPI loopback of the playback device (`_system.wav`, the others) and WASAPI capture of the communications microphone (`_mic.wav`, you), each written by `TrackWriter` as 16-bit mono at the device rate. File stem: `yyyy-MM-dd_HHmmss_<title>`.
4. **Queueing** (`Pipeline/MeetingPipeline`). On stop, recordings shorter than `MinimumMeetingSeconds` are deleted; the rest go into an unbounded `Channel<RecordingResult>`. Every segment carries `MeetingStartedAt`, the start of the call.
5. **Transcription.** One worker reads the channel. For each track the platform's converter (`AudioConverter` through `IAudioPlatform.ConvertForTranscription` on Windows) writes a 16 kHz mono PCM temp file and an RMS envelope (100 ms windows), then the configured `ITranscriber` returns timed segments.
6. **Post-processing.** `EchoFilter` drops mic segments whose words already appear in time-overlapping participant segments. If `KeepAudioFiles` is on, `AudioCompressor` turns each WAV into `.m4a` *before* the note is written, so the frontmatter points at files that exist.
7. **Note** (`Notes/NoteWriter`). Merges both tracks by time, joins consecutive lines of one speaker closer than `MergeGapSeconds`, and writes or appends the note. The path tokens use the start of the call, so every segment of one call lands in the same note, and the default name carries the start time, so two calls never share one. The path template can never escape the vault root. Then `AfterNoteHook` starts the user's command, if any: the first word is the program, started directly without a shell; `{note}`, `{title}` and `{date}` each become one argument quoted by `CommandLineToArgvW` rules and are also set as `NOFORGETTI_NOTE/TITLE/DATE`. Meeting titles are chosen by whoever organised the call, so they must never reach a shell unquoted. Output (first 2000 characters) and exit code are logged.
8. **Clean-up.** Without `KeepAudioFiles` the WAVs are deleted. Kept audio older than `DeleteAudioAfterDays` is purged.
9. **Summary** (optional). If `Summary.AutoSummarize` is on (and, for ChatGPT, `Summary.ChatGptBackgroundConsent` is set), the tray context runs `SummaryService` on the new note in the background; see [Summaries](#summaries).

## Threading

| Thread | What runs there |
|---|---|
| UI thread (WinForms, STA) | Tray icon and menu, call card and notices, `AppWindow` with its `UiBridge` (or the classic `MainWindow`), starting and stopping the recorder, all pipeline and monitor events (posted through the captured `SynchronizationContext`). Bridge messages to the page are marshalled here with `BeginInvoke` |
| WebView2 browser processes | Render the web UI and play audio with `<audio>`; separate processes owned by the WebView2 runtime |
| Device listing (`Task.Run`) | `WindowsHost` lists playback devices and microphones in the background, because slow drivers can take seconds; the page gets a fresh state when the lists change |
| Monitor loop (`Task.Run` + `PeriodicTimer`) | `CallMonitor` polling; events are posted back to the UI thread |
| WASAPI capture threads | `DataAvailable` callbacks write buffers under `lock(writer)`; the mic callback also tracks the peak level |
| Thread-pool timers | WAV header flush every 5 s (same lock), max-duration cut-off, mic-silence check after 60 s, update timer |
| Transcription worker (`Task.Run`) | The single consumer of the channel. Awaits the model-preparation task before each job. Transcribers also guard themselves with a `SemaphoreSlim`. |
| Model preparation task | Downloads the model at startup, reporting progress to the tray status line |
| Named-event waits (`RegisterWaitForSingleObject`) | Installer exit request and remote-control commands; handlers are posted to the UI thread |
| After-note hook | Its own task; awaits the child process only to log output and exit code |
| Summaries | Automatic ones run in `Task.Run` after the note is written; *Summarise* in the history awaits the HTTP calls without blocking the UI. Neither waits for the transcription worker |
| ChatGPT sign-in | A thread-pool loop accepts connections on the loopback listener and serves each one on its own task until the matching redirect arrives; storing a sign-in, token refresh and sign-out share one `SemaphoreSlim` |
| History playback (classic window) | NAudio `WaveOutEvent` playback thread; the end of a recording is posted back to the UI thread. The web UI plays in the page instead |

Rules: keep the pipeline single-consumer so two transcriptions never compete for the CPU; never block the UI thread on transcription; anything a capture thread touches must be safe against the flush timer.

## Detection

Two probes, both independent of the meeting app's UI, so app updates cannot break them. Either one is enough. Each runs twice: once for the desktop meeting apps (`Detection.ProcessNamePattern`, built from the app catalog in `MeetingApps`: 21 meeting, phone and chat apps) and, with `DetectBrowserMeetings`, once for browsers (`BrowserProcessPattern`).

1. **`AudioSessionProbe`** enumerates active capture endpoints and their audio sessions, and matches each active session's process name against the pattern. PID-to-name lookups are cached and the cache is cleared every 150 polls so recycled PIDs cannot cause false positives.
2. **`MicrophoneConsentProbe`** reads `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone`. `LastUsedTimeStop = 0` with a non-zero `LastUsedTimeStart` means "in use right now". Packaged apps are direct subkeys keyed by package family name (e.g. `MSTeams_8wekyb3d8bbwe`), matched with the pattern's anchors removed. Desktop apps live under `NonPackaged` with `#` in place of `\`, and are matched **on the exe name only**: matching the full path once made any program under a folder named `teams` count as Teams, including a Noforgetti checkout that then recorded itself. A marker is trusted only while a matching process is running, because an app that crashes with the mic open leaves "in use" behind.

The app probes win. A browser that uses the microphone may just be dictating, so it only starts a call while `MeetingTitleResolver.BrowserShowsMeeting` finds a window of it whose title (without the browser suffix) matches `BrowserMeetingTitlePattern`. Once a browser call runs, the microphone alone keeps it going, because the meeting tab need not stay the visible one. Each hit sets `CallMonitor.Source`, the process that holds the microphone.

`MeetingTitleResolver` reads the visible top-level window captions of that process only, so a Teams window in the background cannot name a Zoom call. Captions are pipe-delimited and the title is not always the first part (`Meeting join | Weekly sync | Microsoft Teams`), so it takes the first part that is not boilerplate (`Detection.IgnoredWindowTitlePattern` or a built-in list with English and German shell and join-stage names). Browser titles lose the browser name, Edge's profile and "and 2 more pages", and the `Meet - ` prefix of Google Meet. Fallbacks: `Teams Meeting`, `Zoom-Meeting`, `Webex-Meeting`, or `Online meeting` / `Online-Meeting` for a browser. `DetectedCaption` names the source on the call card ("Zoom call detected").

## Recording

- **Track format.** WASAPI delivers 32-bit float, usually stereo (about 1.4 GB per hour and track at 48 kHz). `TrackWriter` writes 16-bit mono at the device rate instead, a quarter of that; speech loses nothing because transcription downmixes anyway. Rare 24- or 32-bit integer devices are written unchanged.
- **Segments.** A RIFF size is 32-bit. `MeetingPipeline` starts a timer for `TrackWriter.SafeLength` (the file stays below 3.8 GB); when it fires, the recording is saved as a segment and continues in a new file with the same title and `MeetingStartedAt`, so it lands in the same note.
- **Loopback keep-alive.** `WasapiLoopbackCapture` delivers no buffers while nothing plays, which desyncs the two tracks. `MeetingRecorder` plays a `SilenceProvider` through `WasapiOut` on the same device, in the device mix format (any other format is rejected).
- **Header flush.** WAV lengths live in the RIFF header, which NAudio normally writes on close. A timer calls `WaveFileWriter.Flush()` every 5 s under the writer lock, so a crash or power loss leaves a valid file missing at most a few seconds.
- **Device loss.** `RecordingStopped` with an exception raises `CaptureFailed` once per recording. The pipeline stops (the segment is queued as its own recording), waits 2 s for Windows to promote a new default device, and starts again with the same title, so the note gets a second section. A second failure within 30 s gives up and reports an error.
- **Muted mic.** The capture callback tracks whether any sample exceeded a peak of 0.001 (about -60 dBFS). If not after 60 s, the user gets a warning.
- **Safety cut-off.** `MaxMeetingHours` (clamped to 0.1–24 h), counted from the start of the call across segments, stops a recording a stuck detector would otherwise run forever.
- **Discard.** `DiscardRecording` stops the recorder, deletes its files and remembers the meeting start; the worker deletes queued segments of that meeting instead of transcribing them.

## Transcription

`ITranscriber` has two members, `PrepareAsync` (download the model if missing) and `TranscribeAsync` (one converted track in, timed segments out). `ITranscriber.Create` picks the implementation from `Transcription.Engine`: `SherpaTranscriber` for an engine found in the `SpeechModel` catalog, `WhisperTranscriber` for `Whisper` and any value it does not know.

**`SpeechModel`** is the catalog of sherpa-onnx models, kept short on purpose: the ones that held up on real, choppy German and English Teams calls. Each entry has the engine value, display name (which the note's `[!info]` line shows), model family, folder, file list, size and the languages it can be locked to.

| Engine | Name | Family | Hugging Face repository (pinned commit) | Size | Languages |
|---|---|---|---|---|---|
| `Parakeet` | Parakeet TDT 0.6B Ultra | `nemo_transducer` | `csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8` @ `402e119` | 671 MB | detects 25 by itself |
| `Cohere` | Cohere Transcribe | Cohere Transcribe | `csukuangfj2/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01` @ `156a470` | 2,888 MB | 14, locked |
| `Canary` | Canary 1B v2 | Canary | `fussraider/canary-1b-v2-sherpa-onnx-int8` @ `4651944` (community export) | 1,415 MB | de, en, es, fr, locked |
| `SenseVoice` | SenseVoice Small | SenseVoice | `csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17` @ `2365bae` | 240 MB | zh, yue, ja, ko, en, detects among them |
| `Omnilingual` | Omnilingual ASR 1B | Omnilingual (CTC) | archive from the `k2-fsa/sherpa-onnx` releases, checked against fixed SHA-256 hashes | 1,032 MB | 1,600+, detects |

URLs are pinned to a commit so that a changed upload cannot reach users unnoticed. `LanguageFor` returns `auto` for Parakeet; for the others it returns `Transcription.Language` if the model knows it, otherwise the app language (or the model's first language). Earlier builds used Parakeet TDT 0.6B v3 under the same engine value, so those installations move to Ultra by themselves; the old folder stays until the user deletes unused models on the Speech recognition page, which removes everything in `models\` except `silero_vad.onnx` and the files of the selected engine.

**`SherpaTranscriber`** runs any catalog model through sherpa-onnx's `OfflineRecognizer` (greedy search; punctuation on for Cohere and Canary, inverse text normalisation on for Cohere). Silero VAD (window 512 samples, threshold 0.4, min silence 0.5 s, min speech 0.25 s, max speech 15 s) cuts the track into speech regions, and each region is decoded separately. The short maximum keeps timestamps fine-grained for the echo filter; the note merges lines again. These decoders stay tied to the audio, so bad audio mostly yields gaps or mishearings rather than Whisper's loops. Two Cohere-specific steps: sherpa-onnx caps Cohere at 6 tokens per second of audio, which cut fast speech mid-word, so each region gets 0.2 s of silence before and 2 s after; and regions shorter than 0.8 s are dropped, because Cohere invents stock phrases for short noise. Threads default to half the logical processors (the performance cores on hybrid CPUs); more threads measured about 2× slower. Model files and `silero_vad.onnx` (GitHub, sherpa-onnx `asr-models` release, not pinned) are downloaded to `.part` files and renamed only when complete.

**`WhisperTranscriber`** uses Whisper.net (whisper.cpp) with the CPU and Vulkan runtimes. Models come from Whisper.net's `WhisperGgmlDownloader` (Hugging Face, `sandrohanea/whisper.net`, not pinned) as `ggml-<Model>.bin`, or from a full path when `Transcription.Model` ends in `.bin`. The app offers `LargeV3Turbo` and `Small`; the other ggml names still work from the config file. Whisper hallucinates on silence, so three independent filters stay in place: the RMS envelope (`SilenceRmsThreshold`), `MinimumProbability`, and a literal and regex list of known hallucinations (`[BLANK_AUDIO]`, "Thank you.", …).

**Echo filter.** With loudspeakers, the mic re-records the others and both tracks transcribe the same sentence. Signal-domain echo cancellation was rejected: the two WASAPI endpoints have independent clocks, so the echo delay drifts over a long meeting. The text-domain filter compares each mic segment's words against a word bag of participant segments within `EchoToleranceSeconds`, and drops it if at least `EchoSimilarityThreshold` of its words match. The loopback track is the clean copy, so the mic side is what goes.

## Summaries

`Summaries/SummaryService` reads the note (strict UTF-8; a note that is not valid UTF-8 is left unchanged), strips the frontmatter and any earlier summary, and sends the rest to the configured provider (`Summary.Provider`: `Claude`, an `ApiSummarizer` provider ID, `ChatGPT`, otherwise Ollama) with fixed instructions: short summary, decisions, action items as a checklist, open questions, in the language of the note (German if it has a `## Transkript` heading or *Ich*/*Teilnehmer* speakers).

- **`OllamaSummarizer`** posts to `<OllamaEndpoint>/api/chat` with `num_ctx = OllamaContextTokens`. Transcripts longer than `OllamaContextTokens × 1.8` characters (about 59,000 by default) are split at line breaks, each part is summarised, and the part summaries are combined in a last call. *Test connection* only reads `/api/tags` and checks that the model is pulled.
- **`ClaudeSummarizer`** uses the official Anthropic SDK. The key comes from `Summary.ClaudeApiKeyProtected`, decrypted by `SecretStore` (DPAPI, current user, fixed entropy); without one the SDK falls back to `ANTHROPIC_API_KEY` or an `ant auth login` profile. SDK errors become short localised messages and only the exception type is logged, never the key. *Test connection* retrieves the model, which costs no tokens. A Claude Pro or Max subscription cannot be used; Anthropic does not allow it in third-party apps.
- **`ApiSummarizer`** covers every other API-key provider with one plain `HttpClient`, because they all speak the OpenAI chat-completions API: OpenRouter, OpenAI, Google Gemini (its OpenAI-compatible endpoint), Mistral, Groq, DeepSeek, xAI, and `Custom` for an own server at `Summary.CustomEndpoint` (LM Studio, vLLM, …). `Providers` holds endpoint, key page, key hint and default model (`openrouter/auto`, `mistral-large-latest`, `deepseek-chat`; the others have none). Each provider has its own entry in `Summary.ApiKeysProtected` (DPAPI via `SecretStore`) and `Summary.ApiModels`. The request sends only `model` and the two messages, because some reasoning models reject `temperature` or `max_tokens`; `finish_reason: content_filter` is an error, `length` appends `_(…)_`. The model list comes from `GET /models`, without embedding, speech, image and similar models; `UiBridge` loads it when a key or address is saved, the provider changes or the page connects. *Test connection* checks the key (OpenRouter: `GET /key`, since its model list needs none) and that the model is listed, without spending tokens. OpenRouter requests carry `HTTP-Referer: https://noforgetti.com/` and `X-OpenRouter-Title: Noforgetti` for attribution. HTTP errors become localised messages with the provider's own error text shortened to 200 characters; the log gets only the provider and the status, never the key or the transcript. Timeout 10 minutes.
- **`ChatGptAccount`** implements OpenAI's *Sign in with ChatGPT* for open-source apps that run locally, written from the public documentation ([developers.openai.com/siwc](https://developers.openai.com/siwc)) without devkit code. Each sign-in registers a fresh client (`client_id=dynamic_agent_client`, with the agent name and an opaque `ext_agent_host_id`) at `auth.openai.com`, using authorization code + PKCE (S256), `state` and `nonce`. A `TcpListener` on `127.0.0.1` (port 1455, or any free port) waits up to 5 minutes for `/auth/callback`; requests with a stale `state` get a page but do not end the attempt. The ID token is checked for issuer (from OpenID discovery), audience, expiry and nonce; its signature is not verified, because it comes straight from the token endpoint over TLS (OpenID Connect Core 3.1.3.7). `chatgpt.json` is created only when a sign-in starts (OpenAI wants the host ID persisted before the first sign-in); it holds the host ID, the client ID and the DPAPI-encrypted token set, which also carries the account email, and is written atomically. A plain `Email` field from preview builds is still read and dropped at the next refresh or sign-in. Access tokens are refreshed when less than 2 minutes remain, one refresh at a time because refresh tokens rotate; a 4xx on refresh clears the sign-in, while 429 and 5xx keep it for the next try. Sign-out revokes the refresh token at the discovered revocation endpoint (three tries) and keeps only the host ID.
- **`ChatGptSummarizer`** posts to `https://api.openai.com/v1/responses` with `store: false` and `stream: true`, as plan usage requires, and reads the server-sent events. Only `response.completed` counts; a stream that stops early or reports `response.failed` / `response.incomplete` is an error, so half a summary never reaches the note. 503 is retried twice; plan-specific error codes (usage limit, plan not eligible, model not found) become short localised messages. The model list comes from `/v1/models` (only `visibility: list`); an empty `ChatGptModel` takes the first. OpenAI requires express consent before background use, so `TrayApplicationContext` runs automatic summaries with ChatGPT only when `Summary.ChatGptBackgroundConsent` is set; the Summary page (a sheet in the web UI, a dialog in `MainWindow`) asks for it once when automatic summaries and ChatGPT are both on, and `UiBridge` keeps `AutoSummarize` off until it is given. Speech recognition cannot use the plan, because plan usage covers no audio.

The result is written as `## Summary` / `## Zusammenfassung` right before the transcript heading, ending with a `_Generated by … Please review before sharing._` (or German) footer line. That footer is how a later run finds the section to replace; a summary heading without it counts as the user's own text and is left alone. Level-1 and level-2 headings in the model's answer are demoted to `###` so they cannot end the section early. The note is read again just before writing, because the pipeline may have appended a section meanwhile, and the new text is written to a temp file and moved over the note.

## Recovery and retention

- `RecoverUnprocessedRecordings` runs whenever the services start (app start, and after settings are applied, which only happens while idle). It groups `*_system.wav` / `*_mic.wav` in the recordings folder by stem and queues them. Start time and title come from the stem. WAVs whose header was never finalised (over 1 MB but under 1 s long) are left untouched rather than mangled.
- A WAV kept because compression failed is renamed `*.kept.wav`, which the recovery glob does not match, so it is not transcribed twice.
- `AudioCompressor` encodes mono AAC at 96 kbit/s through Windows Media Foundation (resampled to 48 kHz if needed), then re-opens the `.m4a` and compares its length with the WAV (tolerance 1 s). Only then is the WAV deleted.
- `PurgeExpiredAudio` deletes `.m4a` and `.kept.wav` files older than `DeleteAudioAfterDays` (by last write time), at startup and after every note. Unprocessed WAVs are never purged.
- Logs are kept for 14 days.

## Settings and live reconfiguration

`ConfigStore` loads `config.json` (comments and trailing commas allowed), fills missing properties with their defaults and saves it back so new settings appear in the file. Installs that never changed the early preview defaults move to the new ones (the Teams-only process pattern, the note name without the start time). A missing file means first run. With WebView2, `TrayApplicationContext` starts the services first and then opens the web window's onboarding (transcript folder, start mode, model download), so the download can show its progress; the classic `MainWindow` instead shows its setup mode (General page, a *Start* button, no auto-save) before starting services.

The pages follow a meeting: History, Recording (step 1), Speech recognition (step 2, always local), Summary (step 3, optional), then General, Privacy and About (`MainPage` keeps the same order). The tray menu only keeps quick actions; everything else is reached through the window. There is no OK button. In the web window every `set` message makes `UiBridge` validate the value, save `config.json` and call `IHostServices.SettingsSaved`; text fields commit on Enter or when they lose focus. Titles remembered on the call card meanwhile are re-read from disk before each save, so the window cannot overwrite them. The classic `MainWindow` edits its own copy and saves it 700 ms after the last change, or when the window closes. Either way the tray context then disposes `CallMonitor` and `MeetingPipeline` and builds new ones with the new config. If a meeting is being recorded or transcribed, the new config is parked and applied when the pipeline reports idle. Turning on *keep audio* sets `Recording.OutputDirectory` to `<transcript folder>\Audio` if it was empty. API keys are encrypted with `SecretStore` as soon as they arrive and never sent back to the page; the state only says whether one is stored.

The History page is built by `MeetingIndex` from the notes themselves: it scans the fixed part of the note path template (`<root>\Meetings` by default) for `.md` files with `source: noforgetti`, reads at most 256 KB of each, takes start, end and model from the `[!info]` lines and finds kept audio by the recorder's file names. There is no database to drift out of sync when people move, edit or delete notes. The search in the web window matches title and excerpt first and otherwise reads the whole note. Saving a note from the editor keeps its frontmatter, line endings and BOM. In the classic window `AudioPlayer` mixes the `_system` and `_mic` files of each recording and plays the recordings of one note back to back on a single timeline.

## Main window (web UI)

Page and host talk through JSON messages: `web/app/src/bridge.js` on the page, `src/Noforgetti.Core/Ui/UiBridge.cs` in the core. This is the Windows side.

- **`AppWindow`** is a WinForms form with a WebView2 control. It serves the bundle from `https://app.noforgetti/` out of the embedded `App/*` resources (`WebResourceRequested`), cancels every navigation to another origin and opens links in the default browser through the bridge. Dev tools are off in Release builds, and browser shortcuts (`Ctrl+F`, `Ctrl+P`, `F5`) go to the page. The page's CSP allows nothing outside `*.noforgetti` except inline styles and `data:` images.
- **Audio.** Each folder that holds meeting audio is mapped to its own virtual host (`audio-0.noforgetti`, …) with `SetVirtualHostNameToFolderMapping`, so `<audio>` can seek with range requests.
- **`UiBridge`** (core) builds the full state snapshot, applies `set` messages and runs actions; everything that needs the OS goes through `IHostServices`, implemented by `WindowsHost` (folder and file pickers, devices, autostart, Recycle Bin, clipboard with HTML, updates). Messages to the page are queued until the page has sent `ready`.
- **Lifetime.** The tray creates the window with `HideOnClose`: closing hides it, so it reopens at once and up to date. WebView2's browser process keeps the user data folder (`%LOCALAPPDATA%\Noforgetti\WebView2`) for a few seconds after a window is disposed, and a new one started meanwhile can stay blank, so a new window and the app's exit wait for it (`WaitForBrowserExit`).
- **Fallback.** `AppWindow.Available()` is false when the WebView2 runtime is missing or the bundle is not in the exe; then the tray uses the classic `MainWindow` and `HistoryPage`, whose notes open in `NoteWindow` (WebView2, `Editor/` bundle) or, without WebView2, in the default program. The classic Summary page offers Ollama, ChatGPT and Claude only.
- **Theme and language.** `state.app.dark` comes from the Windows app theme (`AppsUseLightTheme`, read at start); the page falls back to `prefers-color-scheme`. Texts in the page are `T("English", "Deutsch")`, chosen by `state.app.language`.
- **Building.** `web/app` is Preact with esbuild and plain CSS; `npm run build` writes `index.html`, `app.js` and `app.css` to `src/Noforgetti/App`, which are committed so a .NET build needs no Node.js. `npm run dev` serves the page with `dev/mock-host.js` for browser previews. Third-party licences: `web/app/THIRD-PARTY-NOTICES.md`.

## Localisation

`Program.Main` first reads `UiLanguage` straight from `config.json` (`auto`, `de` or `en`) and, for `de` or `en`, sets the thread cultures to `de-DE` or `en-US`. `Infrastructure/L` then decides once, from `CultureInfo.CurrentUICulture`, whether the UI is German. A change in the window therefore needs a restart; *Restart now* goes through the same graceful exit as an update (waiting for a running meeting) and starts the exe again with `--restarted`, which waits up to 30 s for the old instance's mutex. Every user-facing string is written as `L.T("English", "Deutsch")` at the call site (`L` lives in the core), and the web UI does the same with `T("English", "Deutsch")`; there are no resource files to drift out of sync. Defaults in `AppConfig` that use `L.T` (speaker labels, meeting language, consent sentence) are persisted on first run. Log messages stay English. `--screenshot` sets the UI culture before anything reads `L.German`.

## Installer, single instance and IPC

- `Installer.Install` copies the running exe to `%LOCALAPPDATA%\Programs\Noforgetti\Noforgetti.exe`, creates a Start menu shortcut and optionally a desktop shortcut (via `WScript.Shell`), registers `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Noforgetti` (publisher Noforgetti, with `UninstallString` and `QuietUninstallString`), sets or removes the `HKCU\...\Run` value, and starts the installed copy. `--install --silent` uses the defaults: autostart on, no desktop shortcut.
- Release builds started from anywhere else show `SetupWindow` (*Install*, or *Update X to Y* when `InstalledVersion` is older, with switches for autostart and the desktop shortcut, or *Run without installing*). Debug builds skip it (`#if !DEBUG`).
- `--uninstall` without `--silent` shows `UninstallWindow`, with a switch to also delete `%APPDATA%\Noforgetti` and its size. Before deleting that folder, `Installer.Uninstall` signs out of ChatGPT (revocation at OpenAI, 20 s timeout; on failure it logs a warning and deletes anyway), because deleting `chatgpt.json` alone would leave the grant active. Keeping the data keeps the sign-in.
- Single instance: mutex `Local\Noforgetti.SingleInstance`.
- Before replacing or removing files, the installer signals the named event `Local\Noforgetti.Exit`. An idle copy exits at once. A copy that is recording or transcribing finishes first, so a meeting is never split; if it has not exited within 60 s the installer copies itself to `Noforgetti.update.exe` and reports success, and the running copy starts that staged installer as soon as it is idle. The new version deletes the staged file on startup. Uninstall waits up to 3 minutes instead.
- Uninstall cannot delete the running exe, so it starts a hidden `cmd.exe` that waits a moment and then removes the install folder. Transcripts are never touched; `%APPDATA%\Noforgetti` is removed only if the user agrees (never in `--silent` mode).
- **Remote control** (`RemoteControl`): one auto-reset named event per command, `Local\Noforgetti.start-recording`, `.stop-recording` and `.toggle-recording`. A second `Noforgetti.exe` started with the switch opens and sets the event, or fails with exit code 1 if it does not exist. No port is opened and only processes in the same session can signal.
- `--install` and `--uninstall` are handled before the generic `--` dispatch to `SelfTest`.

## Updates

`Infrastructure/UpdateService`, modelled on Tauri's updater as used by the [Handy](https://github.com/cjpais/handy) app:

1. 30 s after start and then every 24 h (if `Updates.CheckAutomatically`), or on demand, it fetches `https://github.com/noforgetti/noforgetti/releases/latest/download/latest.json`. A plain release asset, not the GitHub API, so there is no rate limit. User agent `Noforgetti/<version>`; nothing else is sent.
2. The manifest has `version`, `notes`, `pub_date`, `url`, `sha256` and `signature`. It is ignored unless the version parses, the hash has 64 hex digits, a signature is present and the URL points at this repository's release downloads. Versions are normalised to `MAJOR.MINOR.PATCH` before comparing.
3. A newer version raises `UpdateAvailable` on the UI thread: notification, *Install update X.Y.Z* at the top of the tray menu, status in the main window.
4. Installing downloads the exe to `%TEMP%\Noforgetti-update-<version>\` and accepts it only if its SHA-256 matches the manifest **and** its ECDSA P-256 / SHA-256 signature (IEEE P1363, base64) verifies against the public key compiled into the app (`docs/signing/noforgetti-update.pub.pem`). Otherwise the file is deleted.
5. The verified exe is started with `--install --silent`, and the running app exits through the same graceful path the installer uses. While recording or transcribing, installation is deferred until the pipeline is idle.
6. Old download folders are deleted at the next start.

## Build and release

- `build.ps1` publishes self-contained, single-file, compressed, win-x64. It deletes `bin\<Config>` and `obj\<Config>` first (incremental builds reuse an assembly stamped with an old `-Version`), fails the build if files escape the bundle, and smoke-tests `--version` from a temp folder.
- `.github/workflows/ci.yml` runs the tests and builds the exe on every push to `main` and every pull request.
- `<Version>` in `src/Noforgetti/Noforgetti.csproj` is the source of truth. A release is published when a commit that raises it reaches `main`; nobody pushes tags by hand.
- `release.ps1 X.Y.Z [-FromUnreleased]` checks for a clean tree, a version higher than the current one and a tag that exists neither locally nor on origin. It requires a `## [X.Y.Z]` changelog section, or with `-FromUnreleased` turns the `[Unreleased]` entries into one (fresh empty `[Unreleased]` heading, compare links updated). It then bumps `<Version>`, runs the tests and commits `Release X.Y.Z`, without tagging or pushing.
- `.github/workflows/release.yml` runs on every push to `main`. A first job (Ubuntu) reads `<Version>` and ends the run if the tag `v<Version>` or a release for it exists. Otherwise the Windows job takes the release notes from `CHANGELOG.md`, runs the tests, builds and verifies one exe per architecture (x64 and ARM64), optionally Authenticode-signs them through SignPath or Azure Artifact Signing, whichever is configured, and checks that signature, then hashes each exe and signs it with the `UPDATE_SIGNING_KEY` secret. The order matters: Authenticode changes the file, so it has to come before the hash and the ECDSA signature. Finally it creates the annotated tag on the built commit and publishes both exes, a `.sig` for each, `SHA256SUMS.txt` and `latest.json` as the latest release. If publishing fails, the tag is deleted again so a re-run does not skip the version. All runs share one concurrency group that never cancels a running release, so a queued run sees the tag of the one before it. Manual runs (`workflow_dispatch`) produce a draft pre-release `vX.Y.Z-test` without `latest.json`, which installed copies never see. Version strings must be `MAJOR.MINOR.PATCH` because they become the Win32 file version.
- `.github/workflows/winget.yml` submits a published release to `microsoft/winget-pkgs` as `Noforgetti.Noforgetti` (publisher Noforgetti) through WinGet Releaser, if the `WINGET_TOKEN` secret is set. The Release workflow calls it as a reusable workflow, because GitHub starts no workflows for releases created with `GITHUB_TOKEN`. The winget manifest installs the exe as installer type `exe`, user scope, with `--install --silent`.

## File formats

| File | Format |
|---|---|
| `<stem>_system.wav`, `<stem>_mic.wav` | 16-bit PCM mono at the device rate (usually 44.1 or 48 kHz), about 350 MB per hour at 48 kHz; integer formats other than 16-bit stay as the device delivers them |
| Temp `ms-<guid>.wav` | 16 kHz mono 16-bit PCM, input to both engines |
| `<stem>_system.m4a`, `<stem>_mic.m4a` | AAC-LC mono, 96 kbit/s, about 45 MB per hour |
| `*.kept.wav` | A WAV kept because compression failed |
| Note `*.md` | Named `<yyyy-MM-dd HHmm> <title>.md` by default (start of the call). UTF-8 Markdown, YAML frontmatter (`type`, `title`, `date`, `start`, `end`, `duration`, `source`, optional `audio`, `tags`), an Obsidian `[!info]` callout, an optional `## Summary` / `## Zusammenfassung` section ending in a `_Generated by …_` footer, then `**[hh:mm:ss] Speaker:** text` paragraphs; appended sections start with `---` and `## HH:mm — title` |
| `config.json` | Indented JSON of `AppConfig`; comments and trailing commas accepted. `Summary.ClaudeApiKeyProtected` and the values of `Summary.ApiKeysProtected` are base64 DPAPI blobs (entropy `Noforgetti.SecretStore.v1`) |
| `chatgpt.json` | JSON with `HostId` (`urn:uuid:…`), `ClientId`, `Tokens` (base64 DPAPI blob of access token, refresh token, expiry and email) and `WelcomeShown`, separate from `config.json`. Written only once a ChatGPT sign-in starts |
| `logs\noforgetti-yyyy-MM-dd.log` | `timestamp [INF|WRN|ERR] message`, UTF-8 |
| `models\` | `sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8\{encoder,decoder,joiner}.int8.onnx` and `tokens.txt`; `sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01\` with `encoder.int8.onnx`, `encoder.int8.onnx.data` (external weights, must sit next to the encoder), `decoder.int8.onnx`, `tokens.txt`; `canary-1b-v2-sherpa-onnx-int8\{encoder,decoder}.int8.onnx` and `tokens.txt`; `sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17\` and `sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05\`, each with `model.int8.onnx` and `tokens.txt`; `ggml-<Model>.bin` (Whisper); `silero_vad.onnx` |

## Known constraints

- **Calls without audio, and meeting tools outside the default patterns,** are not detected; detection keys on a meeting app, or a browser showing a meeting window, using the microphone. Browser detection depends on window titles, which the meeting services may change. Remote control and the tray menu cover the gaps; with the default *Ask* start mode a false start is one click to discard.
- **The window needs the WebView2 runtime.** Without it the classic WinForms window is used, which lacks the API-key providers other than Claude and the in-app note view.
- **Speaker separation is two-way only** (me vs. everyone else). Real diarization of the participants track is not implemented.
- **Bluetooth headsets** drop to the hands-free profile while the mic is open, which lowers the quality of both tracks.
- **No signal-domain echo cancellation**, for the clock-drift reason above.
- **VAD tuning is fixed in code** for all sherpa-onnx models. If far-end VoIP speech gets clipped, it may need to move into config.
- **Cohere drops regions under 0.8 s**, which also loses a lone short "ja". Revisit with a newer Cohere model in a newer sherpa-onnx.
- **The meeting-language list in the app has 16 languages.** Cohere's Greek and Vietnamese (`el`, `vi`) only work through `config.json`.
- **Which Whisper backend loads is not verified.** Whisper.net probes Vulkan and CPU and falls back silently. `Whisper.net.LibraryLoader.RuntimeOptions` exposes `RuntimeLibraryOrder` and `LoadedLibrary` as static members if this needs pinning down.
- **Model downloads are hash-checked only for Omnilingual**, which comes as an archive with fixed SHA-256 hashes. The other sherpa-onnx models come from pinned Hugging Face commits; `silero_vad.onnx` and the Whisper models are not pinned.
- **Authenticode signing is optional.** Until Authenticode signing (SignPath Foundation, planned after the first release) is configured for the Release workflow, SmartScreen warns on first start. Every release carries the project's own ECDSA signature either way, and that signature is what the updater checks.
- **Phi Silica / Windows AI summarisation is blocked** for an unpackaged app: `LanguageModel.GetReadyState()` throws `UnauthorizedAccessException` without MSIX package identity, the `systemAIModels` capability and a Limited Access Feature token. The built-in summaries therefore use Ollama, the ChatGPT plan or an API-key provider instead; the scripts in [`examples/`](../examples/README.md) remain for custom automation through the after-note hook.
- **Windows 10/11 only**, x64 and ARM64 (WASAPI, WinForms, WebView2, Media Foundation, native libraries for both). The core is platform-neutral, but macOS and Linux hosts (Photino, Core Audio, PipeWire, Keychain, libsecret) are still to be written.
