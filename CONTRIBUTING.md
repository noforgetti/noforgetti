# Contributing to Noforgetti

Thanks for helping. Bug reports, ideas, docs fixes and code are all welcome.

Two principles decide most design questions:

1. **Everything stays on the user's computer unless they choose otherwise.** No telemetry, no accounts. By default the only network calls are the speech model download and the update check against GitHub. Audio and transcription never leave the computer; a transcript goes out only when the user picks an online provider for summaries, and the app says so. Proposals that send anything elsewhere without such an explicit choice will not be merged.
2. **Recording is never hidden.** The icon, the call card, the consent reminder and the notifications exist on purpose. Do not add anything that disguises that a call is being recorded.

Please also read the [Code of Conduct](CODE_OF_CONDUCT.md). Security problems go through [SECURITY.md](SECURITY.md), not public issues.

## Development setup

- Windows 10 or 11 (x64 or ARM64), or macOS 14.6 or later on Apple silicon
- [Rust](https://rustup.rs), stable, edition 2024
- Windows: Visual Studio Build Tools with the C++ workload and the Windows SDK. `rustc` does not find them by itself in a plain shell and the shader compiler `fxc.exe` must be known to GPUI. `scripts\rust-env.ps1` does both for the current PowerShell session.
- Mac: Apple's command line tools (`xcode-select --install`); Xcode itself is not needed
- A headset or microphone and speakers, if you touch recording or detection

```powershell
git clone https://github.com/noforgetti/noforgetti.git
cd noforgetti
. .\scripts\rust-env.ps1               # Windows: MSVC tools and GPUI_FXC_PATH for this shell
cargo test -p noforgetti-core           # unit tests: no audio device, no network, no big models
cargo run -p noforgetti                 # the app (a debug build)
```

Things to know:

- **Run cargo from PowerShell, not Git Bash.** Git's `link.exe` shadows MSVC's and the link step fails.
- A source build and an installed copy share the single-instance lock and the data folder (`%APPDATA%\Noforgetti`, on a Mac `~/Library/Application Support/Noforgetti`). Quit the installed Noforgetti first, or point your build elsewhere: `NOFORGETTI_DATA_DIR` moves settings, logs and recordings (and the default notes folder), `NOFORGETTI_MODELS_DIR` the speech models, `NOFORGETTI_MACHINE_DIR` the folder for `policy.json` and `license.json`.
- On a Mac, `cargo run` is enough for the window. To record the sound of a call the app needs a bundle and a signature, because macOS ties the permission to both: `scripts/mac-bundle.sh` makes it, and with an identity of your own in `NOFORGETTI_SIGN_IDENTITY` macOS asks only once.
- `crates/core` is the platform-neutral library, `crates/desktop` the GPUI app. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains both and the reasons behind the odd-looking workarounds. Read it before changing detection, recording or transcription.
- Code that only one operating system needs goes behind `#[cfg(windows)]` or `#[cfg(target_os = "macos")]` in its own module, so the two platforms rarely touch the same lines.

## Verifying changes

Unit tests live next to the code (`#[cfg(test)]`). Prefer tests that need no audio device and no network, so they run in CI; tests that do need a model or a device are `#[ignore]` and you run them yourself. `cargo test -p noforgetti-core` must pass.

Changes to recording, detection, transcription or the window should also be tried end to end. The scripts play a synthetic call (two text-to-speech voices as the "devices", `NOFORGETTI_FAKE_AUDIO`), click through the window with GPUI Kit's driver (a debug build with `--features driver`) and check the note:

```powershell
pwsh -File scripts\e2e.ps1            # Windows: a call, its note, and recovery after a crash
pwsh -File scripts\redraw.ps1         # Windows: the window draws what a click changed
pwsh -File scripts\e2e-update.ps1     # install, signed update, forged update, uninstall (in a temp folder)
scripts/e2e.sh                         # macOS: the same call, note and recovery
scripts/e2e-system-audio.sh <app>      # macOS: what the Mac really plays ends up in the note
scripts/e2e-update.sh <app>            # macOS: disk image, signed update, forged update, removal
```

The scripts need the Parakeet model (taken from the normal model folder, or `-Models <folder>`). They write to a temp folder, never to your real notes. The built app also checks itself:

```powershell
noforgetti.exe --selftest 10           # devices, call detection, a 10 s two-track recording
noforgetti.exe --transcribe <file>     # a file through the configured model, into a test folder
noforgetti --audio-programs            # macOS: which programs use sound, as call detection sees them
```

For window changes, look at the result in light and dark, in German and English, and at the smallest window (760 x 560): `scripts\window-shot.ps1 <process id> <folder>` takes a screenshot of a running window. The README pictures show invented calls; if your change alters the window, say so in the pull request and a maintainer renews them.

## Code conventions

- Rust 2024, small and readable. Comment the *why*, especially for workarounds; do not narrate what the code plainly does.
- Settings live in `crates/core/src/config.rs`: a field with a default, so older and newer versions can read each other's file. A change takes effect at once; there is no Save button.
- Log with the `log` crate. Logs never contain keys, tokens, names from calls or transcript text.
- Keep public APIs of `noforgetti-core` small and documented: the app and other modules call them.
- Commit messages: a short imperative subject ("Stop the mic probe from firing on unrelated programs"), then a body that explains why.

## User-facing text: always both languages

Every string a user can see goes through `t("English", "Deutsch")` from `noforgetti_core::i18n`, with both texts side by side at the call site, so a missing translation cannot happen:

```rust
let label = t("Transcribing", "Wird transkribiert");
```

German uses the informal *du* and plain wording. It says "Gespräch", not "Meeting" (only the group name "Meeting-Apps" keeps it), and "Rechner", not "PC". Log messages and error texts meant for developers stay English only.

## Adding a setting

1. Add the field with its default and a doc comment to `crates/core/src/config.rs`. Its name is what an organisation's rule uses (`group.setting`, see `crates/core/src/policy.rs`).
2. If ordinary users need it, show it in the window (`crates/desktop/src/ui/settings*.rs`), with a locked state when a rule fixes it.
3. If IT may want to fix it, add it to the table in [the deployment guide](site/pages/deploy.en.md) and its German twin `deploy.de.md`; describe what users see in the matching help page under `site/pages/`.
4. Add a line under `[Unreleased]` in [CHANGELOG.md](CHANGELOG.md).

The website, including the help and the IT guide, is built from `site/` (`node site/build.mjs <folder>` writes it; it needs only Node.js 24 and stops on a missing translation or a dead link).

## Pull requests

Keep a PR to one topic. Before you open it, tick the boxes in the [template](.github/PULL_REQUEST_TEMPLATE.md): tests green, both languages, docs and changelog, nothing new sent off the computer, and no real names, meeting titles or customer data in screenshots, logs or examples.

CI builds and tests every pull request on Windows (x64 and ARM64) and macOS, including pull requests from forks. Those runs get no repository secrets, and none are needed. For a first contribution GitHub may hold the run until a maintainer approves it.

Noforgetti is open source under the [GNU GPL 3.0 or later](LICENSE). When you open a pull request you license your contribution to everyone, the maintainer included, under the MIT licence in [NOTICE.md](NOTICE.md#contributions): it ships in Noforgetti under the GPL and, should that ever be needed, under other terms too. You keep your copyright and your name stays in the history. There is nothing else to sign and no sign-off line to add. Forks are welcome under the GPL; a changed version you pass on needs its own name and logo ([NOTICE.md](NOTICE.md#name-and-logo)).

## Where to start

Issues labelled [`good first issue`](https://github.com/noforgetti/noforgetti/labels/good%20first%20issue) are small and clearly scoped; [`help wanted`](https://github.com/noforgetti/noforgetti/labels/help%20wanted) marks agreed changes anyone may pick up. Leave a comment on the issue before you start, so two people don't build the same thing.
