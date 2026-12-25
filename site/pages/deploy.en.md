---
id: deploy
slug: deploy
title: Deploying Noforgetti
description: Rules for IT, the licence for every user of a computer, starting values, updates, offline mode and every network address Noforgetti contacts.
kind: business
updated: 2026-12-25
---

Noforgetti runs on {{os}}. It runs per user and needs no service and no driver. This guide is for IT: how to start and remove it, the rules that fix settings for everyone, the licence file for every user of a computer, starting values, updates, offline mode, every network connection the app makes, and what the missing code signature means. It describes Noforgetti 0.9 (December 2026).

## At a glance

| What | Where or how |
|---|---|
| Systems | Windows 10 and 11, x64 and ARM64 |
| Hardware | Recommended: 16 GB of memory and a processor with 8 threads; at least 8 GB and 4 threads. While transcribing the speech model uses about 1.5 GB, each model takes 1 to 6 GB of disk space. The app shows under *Settings → Info* how well the computer suits it |
| Program | Runs per user in the user's session. No service, no driver, nothing written under `HKLM`; the app only reads rules there |
| Settings | `%APPDATA%\Noforgetti\settings.json` |
| Other data of the user | `%APPDATA%\Noforgetti`: `secrets.json` (API keys), `chatgpt.json`, `voices.json`, `templates.json`, `logs\`, `models\`, `recordings\` |
| Notes | The notes folder, by default `Documents\Noforgetti`. The notes lie in `Meetings\<year-month>` below it |
| Machine folder | `C:\ProgramData\Noforgetti`: `policy.json` (rules) and `license.json` (licence for all users of the computer) |
| Rules | Registry `HKLM\SOFTWARE\Policies\Noforgetti` (also `HKCU\SOFTWARE\Policies\Noforgetti` per user) or `policy.json` in the machine folder |
| Autostart | Value `Noforgetti` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| Window | Noforgetti's own window. It needs no WebView2 and no browser component |

For a Mac, the code uses these places: `~/Library/Application Support/Noforgetti` for the data, `~/Documents/Noforgetti` for the notes and `/Library/Application Support/Noforgetti` for `policy.json` and `license.json`. Rules from the registry exist only on Windows.

`%APPDATA%` is the roaming folder. With roaming profiles or folder redirection, keep `Noforgetti\models` and `Noforgetti\recordings` out of the profile: the models take several gigabytes.

## Download

Every version is on [GitHub releases](https://github.com/noforgetti/noforgetti/releases/latest). Before you distribute a file, calculate its hash, for example to record it in your software distribution tool or for an application control rule:

```powershell
Get-FileHash .\<file> -Algorithm SHA256
```

## Start, autostart and removal

Noforgetti runs once per user. A second start, for example from the Start menu or by double-clicking a file, hands over to the running copy and ends.

Command line:

- `--tray` starts without opening the window. This is what the autostart entry uses.
- Files given as arguments are handled by the running copy: licence files (`.nflicense` or `.json`) are loaded, audio and video files are transcribed.
- `--transcribe <file or folder>... --out <folder>` transcribes without a window and ends, for scripts. [More about it](@whisper-windows).

Autostart is the per-user value `Noforgetti` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, with the program's path and `--tray`. The app sets it when **Start when signing in** (`general.autostart`) is on, which it is by default, and removes it when the setting is off. You can fix the setting by rule.

To remove Noforgetti, start it with `--uninstall --silent`; with `--remove-data`, `%APPDATA%\Noforgetti` goes too. That folder holds settings, keys, logs, models, kept audio and voiceprints. The notes in the notes folder stay. If a user was signed in with ChatGPT, deleting the folder leaves Noforgetti's access at OpenAI in place. Only **Sign out** in the app revokes it.

## Intune and other tools

Software distribution and RMM tools can roll out everything on this page that is a file or a registry value:

- the licence file: a script in a Win32 app with install behaviour **System** (see the next section)
- the rules: registry values under `HKLM\SOFTWARE\Policies\Noforgetti` or `policy.json`, also from a script run as **System**, or from Group Policy preferences (see [Rules for IT](#rules-for-it))
- starting values and a copied models folder: both live in the user's profile, so the script runs in the context of the signed-in user, which many tools call "run as logged-on user"

Detection rules: the licence by "file `C:\ProgramData\Noforgetti\license.json` exists", the rules by "registry value exists" under `HKLM\SOFTWARE\Policies\Noforgetti`.

## Licence for every user of a computer

The licence file of a support package comes by email once the invoice is paid. It is named `<name>.nflicense`. For all users of a computer, copy it to the machine folder under the name `license.json`. This step may run as SYSTEM or admin:

```powershell
New-Item -ItemType Directory -Force "$env:ProgramData\Noforgetti" | Out-Null
Copy-Item .\Muster.nflicense "$env:ProgramData\Noforgetti\license.json" -Force
```

In Intune, put both lines into a script in a Win32 app with install behaviour **System**, with the detection rule "file `C:\ProgramData\Noforgetti\license.json` exists".

Every user of the computer is then covered. **Settings → Licence** shows the licence with "Provided by your IT" and offers no buttons to load another file or to buy. A user without IT can load a file for themselves by double-clicking the `.nflicense` file, which copies it to `%APPDATA%\Noforgetti\license.json`.

Which file counts when a user has their own licence as well: Noforgetti checks both. A valid licence beats an expired one; of two valid ones, the one with the later end date counts; with the same date, the user's file. Files with a broken or foreign signature are ignored and noted in the log. A licence file is a few hundred bytes; files over 64 KB are not read.

Renewals need nothing from you. From 45 days before until 60 days after the end date, the app asks the licence server for the renewed file a few minutes after start and then once a day, and sends only the licence ID (`GET /license/latest?id=<licence ID>`). It saves the renewed file in the user's `%APPDATA%\Noforgetti\license.json`, which from then on counts because of its later end date, and still shows it as provided by IT. The file in `ProgramData` stays as it is; you can replace it with the new file, but you do not have to. The end date in the app lies 30 days after the end of the paid period, so a late renewal never shows as expired. If your network blocks `license.noforgetti.com`, or Offline mode is on, nothing is locked; place the renewed file yourself.

An installation that has any rule counts as managed by the organisation. There, Noforgetti never asks for support. Noforgetti is open source (GPL 3.0) and free for every organisation; a support package's licence file is only a proof and unlocks nothing.

## Rules for IT

Noforgetti has no ADMX templates. Instead, any setting can be fixed by rule, from the registry or from a file. A fixed setting shows a lock and "Set by your organisation" in the app, and users cannot change it. The rules are applied on top of the user's `settings.json` at every start. A hand-edited file does not override them.

Where the rules come from:

- Registry `HKLM\SOFTWARE\Policies\Noforgetti` for everyone on the computer. Group Policy preferences, Intune scripts or any other tool can write it.
- Registry `HKCU\SOFTWARE\Policies\Noforgetti` for single users.
- `policy.json` in the machine folder, `C:\ProgramData\Noforgetti\policy.json`, for tools that find files easier than registry values. The folder and the file must belong to the administrators or the system, and users may only read there; otherwise Noforgetti ignores the file and says so in the error log.

If the same setting is in several places, `HKLM` beats `HKCU`, and the registry beats `policy.json`. Rules are read once at start, so a changed rule applies the next time Noforgetti starts.

Every value is named after one setting, as `group.setting`, for example `recording.start_mode`. Strings are `REG_SZ` or `REG_EXPAND_SZ`. Switches and numbers are `REG_DWORD`: `1` is on, `0` is off. A list, such as `recording.disabled_apps`, is one string with the entries separated by semicolons. In `policy.json` the values are plain JSON: `true`, numbers, strings and arrays. A name for a whole group such as `summary`, a name that is no setting and a value of the wrong kind are ignored, and the log notes the name.

```powershell
# Rules for everyone on this computer, run as admin or SYSTEM
$key = "HKLM:\SOFTWARE\Policies\Noforgetti"
New-Item -Path $key -Force | Out-Null
New-ItemProperty $key -Name "recording.start_mode" -Value "Manual" -PropertyType String -Force | Out-Null
New-ItemProperty $key -Name "recording.disabled_apps" -Value "WhatsApp;Discord" -PropertyType String -Force | Out-Null
New-ItemProperty $key -Name "privacy.offline" -Value 1 -PropertyType DWord -Force | Out-Null
```

The same as a file, `C:\ProgramData\Noforgetti\policy.json`. Write it as UTF-8 without a byte order mark, which the default encoding of Windows PowerShell 5.1 does not do:

```json
{
  "recording.start_mode": "Manual",
  "recording.disabled_apps": ["WhatsApp", "Discord"],
  "privacy.offline": true
}
```

A selection of the settings companies often fix, with the default of each. A rule can name every other setting in the same way.

| Setting | Values | Default | Effect |
|---|---|---|---|
| `recording.start_mode` | `Ask`, `Always`, `Manual` | `Ask` | `Manual` records only when the user starts it. `Always` records every detected conversation without asking |
| `recording.disabled_apps` | list of app IDs | none | Apps whose calls are not detected: `Teams`, `GoogleMeet`, `Zoom`, `Webex`, `GoTo`, `Jitsi`, `Whereby`, `3CX`, `PhoneLink`, `WhatsApp`, `Slack`, `RingCentral`, `Dialpad`, `Aircall`, `Swyx`, `Cloudya`, `Jabber`, `Zoiper`, `MicroSIP`, `Linphone`, `Signal`, `Telegram`, `Discord` |
| `recording.keep_audio_days` | `0`, number of days, `-1` | `30` | How long the audio stays after the note is written. `0` deletes it at once, `-1` keeps it for ever |
| `recording.minimum_seconds` | seconds | `20` | Shorter recordings are discarded without a note. `0` keeps every recording |
| `recording.max_hours` | hours | `6` | A recording stops by itself after this long |
| `recording.hide_in_screen_share` | `0`, `1` | `0` | Hides the card and the small display from screen sharing |
| `recording.read_call_window` | `0`, `1` | `1` | Reads in the Teams window who is there, who is speaking and whether the user is muted |
| `transcription.model` | `parakeet`, `cohere`, `canary`, `omnilingual`, `whisper` | `parakeet` | Speech model |
| `transcription.separate_speakers` | `0`, `1` | `1` | Tells the voices on the participants track apart |
| `transcription.remember_voices` | `0`, `1` | `0` | Saves voiceprints of named people |
| `transcription.verbatim` | `0`, `1` | `0` | Also writes "um" and words said twice (`cohere` only) |
| `summary.provider` | `local`, `chatgpt`, `api`, `ollama` | not set | Who writes summaries, answers *Ask* and translates. `local` is the built-in model |
| `summary.api_provider` | `anthropic`, `openrouter`, `openai`, `gemini`, `mistral`, `groq`, `deepseek`, `xai`, `custom` | `anthropic` | Provider when `summary.provider` is `api`. `custom` is your own OpenAI-compatible server |
| `summary.custom_endpoint`, `summary.ollama_url` | address | empty, `http://localhost:11434` | Your own server for summaries, and the Ollama address |
| `summary.auto` | `0`, `1` | `0` | Summarise every conversation without a click |
| `privacy.offline` | `0`, `1` | `0` | Offline mode: no connection leaves the computer (see [Network connections](#network-connections)) |
| `privacy.crash_reports` | `0`, `1` | `0` | Whether crash reports may be sent |
| `privacy.consent_reminder` | `0`, `1` | `0` | The line "Does everyone know?" on the card |
| `privacy.consent_notice` | text | empty | Your wording of the notice for the chat. Empty means the default text |
| `updates.auto` | `0`, `1` | `1` | Check for updates automatically |
| `updates.beta` | `0`, `1` | `0` | Receive beta versions |
| `general.language` | `auto`, `de`, `en` | `auto` | Language of the app and of new notes |
| `general.name` | Text | empty | The user's name in the note. Empty means “Me” |
| `general.notes_folder` | full path | empty | Notes folder. Empty means `Documents\Noforgetti`, which lies in OneDrive if *Documents* is redirected there |
| `general.watch_folder` | full path | empty | Watched folder: new audio files in it are transcribed by themselves (not what is there when it is set). Empty means off |
| `general.autostart` | `0`, `1` | `1` | Start when signing in |

To keep transcripts on the computer, fix `summary.provider` to `local`, or to `ollama` together with a `summary.ollama_url` that points to this computer. A user then cannot pick a cloud provider.

### Starting values

If you only want to give users a starting point they may change, put a `settings.json` into `%APPDATA%\Noforgetti` before the first start. Missing settings take their defaults. The file is nested JSON: `{ "recording": { "keep_audio_days": 0 } }` sets `recording.keep_audio_days`. Things to know:

- Write full paths. Noforgetti does not expand variables such as `%USERPROFILE%`, so create the file per user with a script that runs as that user.
- Write UTF-8 without a byte order mark. A file that cannot be read is kept as `settings.json.broken`, and the app starts with its defaults.
- Put the file in place while Noforgetti is closed. The app writes the whole file again whenever a user changes a setting.
- Changes by hand apply at the next start of Noforgetti.

```powershell
# install.ps1: starting values for the signed-in user, if there are none yet
$dir  = Join-Path $env:APPDATA "Noforgetti"
$file = Join-Path $dir "settings.json"
if (-not (Test-Path $file)) {
    New-Item -ItemType Directory -Force $dir | Out-Null
    $json = @{
        general   = @{ notes_folder = Join-Path $env:USERPROFILE "Noforgetti" }
        recording = @{ keep_audio_days = 0 }
    } | ConvertTo-Json -Depth 5
    [System.IO.File]::WriteAllText($file, $json, (New-Object System.Text.UTF8Encoding $false))
}
```

## Updates

By default Noforgetti checks for a new version once a day at GitHub, without personal data. If one exists, the **About** page and the menu at the icon offer it. The user installs it with **Install**. An update is never installed during a recording; it waits until the recording is done. Before it installs, Noforgetti checks the update's signature against the public key built into the app, and discards the download if the check fails.

To manage versions yourself, fix `updates.auto` to `0` by rule, or let users untick **Check for updates automatically** on the *About* page. **Check now** on the *About* page still works on demand. Offline mode stops every check.

## Network connections

Noforgetti makes no connection in offline mode, except to this computer (see below). Otherwise all connections are HTTPS on port 443, except Ollama and your own summary server, which use the address you set. Noforgetti goes through the Windows proxy settings, including the per-user proxy, PAC files and WPAD. If the proxy asks for the Windows sign-in, Noforgetti gives it. The certificates come from the Windows certificate store, so a company's TLS inspection works as in the browser. Addresses on the computer itself are reached directly. Every request carries the user agent `Noforgetti/<version>`. There is no telemetry and no analytics. Crash reports leave only if a user switches them on.

| Host | When | What is sent | To avoid it |
|---|---|---|---|
| `huggingface.co` and the download servers it redirects to | When a speech model is needed for the first time, after switching the speech model, for the model that recognises voices, and for the built-in AI model once a user switches on summaries with it | Download requests for model files | Copy the models folder (below) |
| `github.com` and GitHub's download servers | The model that tells speakers apart, and the runtime of the built-in AI model and of the speech model `cohere` along with them | Download requests | Copy the models folder |
| `github.com` and GitHub's download servers, with `updates.beta` also `api.github.com` | Update check once a day and **Check now**; download when an update is installed | The user agent only | `updates.auto` set to `0`, or Offline mode |
| `license.noforgetti.com` | Only with a licence that has an end date, from 45 days before until 60 days after the end date: a few minutes after start and then daily (`GET /license/latest?id=<licence ID>`) | The licence ID | Offline mode, or block it and place renewed files yourself |
| `ingest.de.sentry.io` (Sentry, EU) | When a user clicks **Send** in the feedback window for a problem or praise. A crash report goes at the next start, only if `privacy.crash_reports` is on | The message, then version, system (Windows version and build), architecture, speech model and app language. For a problem, optionally the last 300 log lines, cleaned. A crash report: the cleaned error, the same facts and the cleaned last 300 log lines | Offline mode, or block it; crash reports are off by default |
| `api.openai.com`, `auth.openai.com` | Only if a user picks ChatGPT for summaries: summarising, *Ask*, translating, sign-in, loading models | The note's text when summarising: title, date, times, the user's own notes and the transcript, plus the word list | Fix `summary.provider`, or block at the proxy |
| `api.anthropic.com`, `openrouter.ai`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.mistral.ai`, `api.groq.com`, `api.deepseek.com`, `api.x.ai` | Only if a user picks that provider with an API key | As above, plus the user's API key | Fix `summary.provider`, or block at the proxy |
| The Ollama address, `http://localhost:11434` by default, or your own server's address | Only with these providers | As above, to that address | |
| The server in a user's calendar link, for example `calendar.google.com` or `outlook.office365.com` | Only if a user connects their calendar: at the start, every 15 minutes and when a recording starts | The request for the link | Block it at the proxy, or offline mode |

Noforgetti treats an Ollama or own server on another computer like a cloud provider. In offline mode it reaches only addresses on this computer.

Locally, Noforgetti listens only on `127.0.0.1`: for up to five minutes during a ChatGPT sign-in (port 1455 if free, else any free port) and for the built-in AI model and the speech model Cohere Transcribe on a random port each, which answers only with a key made at each start. A second start of Noforgetti reaches the running one through a local channel, not a network port. Links in the window, such as the website, the licence shop, the customer portal or a provider's key page, open in the browser and are not connections of the app.

### Without access to the model downloads

Some filters, such as Zscaler, block large downloads from unknown programs. Noforgetti then says so. Install it on a computer where the download works, pick the same speech model there and, if needed, download the built-in AI model, then copy `%APPDATA%\Noforgetti\models` to the same place on the other computers while Noforgetti is closed there. Only whole files count, so a half-copied folder is not mistaken for a finished one. Intune or any other software distribution can roll out the folder. Copy between computers of the same architecture: the speech models fit x64 and ARM64, the runtime of the built-in AI model (folder `models\llm`) does not.

### Fully offline

Switch on Offline mode (`privacy.offline`, under **Settings → Privacy**, also by rule), and copy the models folder first, because Offline mode also stops the model downloads. Recording and transcription need no internet anyway. Summaries then work with the built-in model or with Ollama on the same computer, or stay off. A server in your network does not work in Offline mode. If you need one, leave Offline mode off and fix the rules instead: `updates.auto` to `0`, `privacy.crash_reports` to `0` and `summary.provider` to the server you allow.

## Code signing, SmartScreen and application control

The program is not yet signed with an Authenticode certificate. Updates carry the project's own ECDSA signature, which the app checks before it installs one.

- SmartScreen may warn about an unknown publisher on the first start of a downloaded file. **More info**, then **Run anyway** continues.
- AppLocker's default rules let normal users run programs only under `%WINDIR%` and `%PROGRAMFILES%`. A per-user installation lies in the user profile, so Noforgetti needs its own rule. A publisher rule is not possible without a signature, which leaves a hash rule or a path rule. A hash rule is the safer choice, but the hash changes with every version: fix `updates.auto` to `0` and add the new hash with each version you roll out. A path rule survives updates, but points into the user profile, which users can write to, and Microsoft advises against path rules for such places. AppLocker understands only its own path variables such as `%OSDRIVE%`, not `%LOCALAPPDATA%`.
- App Control for Business (WDAC) and Smart App Control may block the program as well. For App Control, a hash rule works the same way as above.

## Help

Questions about rollouts: [hello@noforgetti.com](mailto:hello@noforgetti.com). Buying and the licence: [Noforgetti for companies](/business/). Data protection and works council: [For data protection officers and works councils](/privacy-pack/).
